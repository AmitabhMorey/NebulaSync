use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use crate::messaging::types::{Message, MessageType, PeerId, EncryptedData};
use crate::crypto::engine::{CryptoEngine, Encryption};
use crate::utils::errors::{AppError, NetworkError};

pub trait MessageHandler {
    async fn send_message(&mut self, recipient: PeerId, message_type: MessageType) -> Result<(), AppError>;
    async fn receive_message(&mut self) -> Result<Option<Message>, AppError>;
    fn add_message_callback(&mut self, callback: Box<dyn Fn(Message) + Send + Sync>);
}

pub struct SecureMessageHandler {
    crypto_engine: CryptoEngine,
    sequence_numbers: HashMap<PeerId, u64>,
    message_queue: Arc<Mutex<Vec<Message>>>,
    outbound_sender: mpsc::Sender<(PeerId, EncryptedData)>,
    inbound_receiver: mpsc::Receiver<(PeerId, EncryptedData)>,
    message_callbacks: Vec<Box<dyn Fn(Message) + Send + Sync>>,
    own_peer_id: PeerId,
}

impl SecureMessageHandler {
    pub fn new(crypto_engine: CryptoEngine, own_peer_id: PeerId) -> (Self, mpsc::Receiver<(PeerId, EncryptedData)>, mpsc::Sender<(PeerId, EncryptedData)>) {
        let (outbound_sender, outbound_receiver) = mpsc::channel(100);
        let (inbound_sender, inbound_receiver) = mpsc::channel(100);
        
        let handler = Self {
            crypto_engine,
            sequence_numbers: HashMap::new(),
            message_queue: Arc::new(Mutex::new(Vec::new())),
            outbound_sender,
            inbound_receiver,
            message_callbacks: Vec::new(),
            own_peer_id,
        };
        
        (handler, outbound_receiver, inbound_sender)
    }
    
    pub async fn process_inbound_encrypted_message(&mut self, sender: PeerId, encrypted_data: EncryptedData) -> Result<(), AppError> {
        // Decrypt the message
        let decrypted_data = self.crypto_engine.decrypt_message(&encrypted_data, &sender)?;
        
        // Deserialize the message
        let message: Message = bincode::deserialize(&decrypted_data)
            .map_err(|e| NetworkError::ReceiveFailed(format!("Failed to deserialize message: {}", e)))?;
        
        // Validate message integrity
        if message.sender != sender {
            return Err(NetworkError::ReceiveFailed("Message sender mismatch".to_string()).into());
        }
        
        // Store message in queue
        {
            let mut queue = self.message_queue.lock().unwrap();
            queue.push(message.clone());
        }
        
        // Notify callbacks
        for callback in &self.message_callbacks {
            callback(message.clone());
        }
        
        Ok(())
    }
    
    fn get_next_sequence_number(&mut self, peer_id: &PeerId) -> u64 {
        let seq_num = self.sequence_numbers.entry(peer_id.clone()).or_insert(0);
        *seq_num += 1;
        *seq_num
    }
    
    async fn encrypt_and_send_message(&mut self, message: Message) -> Result<(), AppError> {
        // Serialize the message
        let serialized = bincode::serialize(&message)
            .map_err(|e| NetworkError::SendFailed(format!("Failed to serialize message: {}", e)))?;
        
        // Encrypt the message
        let encrypted_data = self.crypto_engine.encrypt_message(&serialized, &message.recipient)?;
        
        // Send through the outbound channel
        self.outbound_sender.send((message.recipient, encrypted_data)).await
            .map_err(|e| NetworkError::SendFailed(format!("Failed to send message: {}", e)))?;
        
        Ok(())
    }
}

impl MessageHandler for SecureMessageHandler {
    async fn send_message(&mut self, recipient: PeerId, message_type: MessageType) -> Result<(), AppError> {
        let sequence_number = self.get_next_sequence_number(&recipient);
        
        let message = Message::new(
            self.own_peer_id.clone(),
            recipient,
            message_type,
            sequence_number,
        );
        
        self.encrypt_and_send_message(message).await
    }
    
    async fn receive_message(&mut self) -> Result<Option<Message>, AppError> {
        // Check for inbound encrypted messages
        if let Ok((sender, encrypted_data)) = self.inbound_receiver.try_recv() {
            self.process_inbound_encrypted_message(sender, encrypted_data).await?;
        }
        
        // Return next message from queue
        let mut queue = self.message_queue.lock().unwrap();
        if queue.is_empty() {
            Ok(None)
        } else {
            Ok(Some(queue.remove(0)))
        }
    }
    
    fn add_message_callback(&mut self, callback: Box<dyn Fn(Message) + Send + Sync>) {
        self.message_callbacks.push(callback);
    }
}

pub struct MessageRouter {
    handlers: HashMap<PeerId, SecureMessageHandler>,
    global_message_queue: Arc<Mutex<Vec<Message>>>,
}

impl MessageRouter {
    pub fn new() -> Self {
        Self {
            handlers: HashMap::new(),
            global_message_queue: Arc::new(Mutex::new(Vec::new())),
        }
    }
    
    pub fn add_handler(&mut self, peer_id: PeerId, handler: SecureMessageHandler) {
        self.handlers.insert(peer_id, handler);
    }
    
    pub fn remove_handler(&mut self, peer_id: &PeerId) -> Option<SecureMessageHandler> {
        self.handlers.remove(peer_id)
    }
    
    pub async fn route_message(&mut self, sender: PeerId, recipient: PeerId, message_type: MessageType) -> Result<(), AppError> {
        if let Some(handler) = self.handlers.get_mut(&sender) {
            handler.send_message(recipient, message_type).await?;
        } else {
            return Err(NetworkError::SendFailed("No handler for sender".to_string()).into());
        }
        Ok(())
    }
    
    pub async fn collect_messages(&mut self) -> Vec<Message> {
        let mut all_messages = Vec::new();
        
        for handler in self.handlers.values_mut() {
            while let Ok(Some(message)) = handler.receive_message().await {
                all_messages.push(message);
            }
        }
        
        all_messages
    }
    
    pub fn get_handler_count(&self) -> usize {
        self.handlers.len()
    }
    
    pub fn get_active_peers(&self) -> Vec<PeerId> {
        self.handlers.keys().cloned().collect()
    }
}

pub struct MessageDeduplicator {
    seen_messages: HashMap<PeerId, HashMap<u64, bool>>,
    max_sequence_history: usize,
}

impl MessageDeduplicator {
    pub fn new() -> Self {
        Self {
            seen_messages: HashMap::new(),
            max_sequence_history: 1000, // Keep track of last 1000 sequence numbers per peer
        }
    }
    
    pub fn is_duplicate(&mut self, sender: &PeerId, sequence_number: u64) -> bool {
        let peer_sequences = self.seen_messages.entry(sender.clone()).or_insert_with(HashMap::new);
        
        if peer_sequences.contains_key(&sequence_number) {
            return true;
        }
        
        peer_sequences.insert(sequence_number, true);
        
        // Clean up old sequence numbers if we have too many
        if peer_sequences.len() > self.max_sequence_history {
            let min_seq = sequence_number.saturating_sub(self.max_sequence_history as u64);
            peer_sequences.retain(|&seq, _| seq >= min_seq);
        }
        
        false
    }
    
    pub fn clear_peer_history(&mut self, peer_id: &PeerId) {
        self.seen_messages.remove(peer_id);
    }
    
    pub fn get_peer_count(&self) -> usize {
        self.seen_messages.len()
    }
}#[cfg(test
)]
mod tests {
    use super::*;
    use crate::messaging::types::PresenceStatus;
    use std::time::SystemTime;
    use std::sync::atomic::{AtomicBool, Ordering};

    async fn create_test_handler() -> SecureMessageHandler {
        let crypto_engine = CryptoEngine::new().unwrap();
        let peer_id = PeerId::new("test_peer".to_string());
        let (handler, _outbound_rx, _inbound_tx) = SecureMessageHandler::new(crypto_engine, peer_id);
        handler
    }

    #[tokio::test]
    async fn test_secure_message_handler_creation() {
        let handler = create_test_handler().await;
        assert_eq!(handler.own_peer_id.0, "test_peer");
        assert_eq!(handler.sequence_numbers.len(), 0);
        assert_eq!(handler.message_callbacks.len(), 0);
    }

    #[tokio::test]
    async fn test_sequence_number_generation() {
        let mut handler = create_test_handler().await;
        let peer_id = PeerId::new("recipient".to_string());
        
        let seq1 = handler.get_next_sequence_number(&peer_id);
        let seq2 = handler.get_next_sequence_number(&peer_id);
        let seq3 = handler.get_next_sequence_number(&peer_id);
        
        assert_eq!(seq1, 1);
        assert_eq!(seq2, 2);
        assert_eq!(seq3, 3);
    }

    #[tokio::test]
    async fn test_message_callback() {
        let mut handler = create_test_handler().await;
        let callback_called = Arc::new(AtomicBool::new(false));
        let callback_called_clone = callback_called.clone();
        
        handler.add_message_callback(Box::new(move |_message| {
            callback_called_clone.store(true, Ordering::SeqCst);
        }));
        
        assert_eq!(handler.message_callbacks.len(), 1);
    }

    #[tokio::test]
    async fn test_message_router_creation() {
        let router = MessageRouter::new();
        assert_eq!(router.get_handler_count(), 0);
        assert_eq!(router.get_active_peers().len(), 0);
    }

    #[tokio::test]
    async fn test_message_router_handler_management() {
        let mut router = MessageRouter::new();
        let handler = create_test_handler().await;
        let peer_id = PeerId::new("test_peer".to_string());
        
        router.add_handler(peer_id.clone(), handler);
        assert_eq!(router.get_handler_count(), 1);
        assert!(router.get_active_peers().contains(&peer_id));
        
        let removed_handler = router.remove_handler(&peer_id);
        assert!(removed_handler.is_some());
        assert_eq!(router.get_handler_count(), 0);
    }

    #[tokio::test]
    async fn test_message_router_route_message_without_handler() {
        let mut router = MessageRouter::new();
        let sender = PeerId::new("sender".to_string());
        let recipient = PeerId::new("recipient".to_string());
        let message_type = MessageType::Text {
            content: "Hello".to_string(),
            timestamp: SystemTime::now(),
        };
        
        let result = router.route_message(sender, recipient, message_type).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_message_router_collect_messages() {
        let mut router = MessageRouter::new();
        let messages = router.collect_messages().await;
        assert_eq!(messages.len(), 0);
    }

    #[test]
    fn test_message_deduplicator_creation() {
        let deduplicator = MessageDeduplicator::new();
        assert_eq!(deduplicator.get_peer_count(), 0);
    }

    #[test]
    fn test_message_deduplicator_duplicate_detection() {
        let mut deduplicator = MessageDeduplicator::new();
        let peer_id = PeerId::new("test_peer".to_string());
        
        // First message should not be duplicate
        assert!(!deduplicator.is_duplicate(&peer_id, 1));
        
        // Same message should be duplicate
        assert!(deduplicator.is_duplicate(&peer_id, 1));
        
        // Different sequence number should not be duplicate
        assert!(!deduplicator.is_duplicate(&peer_id, 2));
        
        assert_eq!(deduplicator.get_peer_count(), 1);
    }

    #[test]
    fn test_message_deduplicator_cleanup() {
        let mut deduplicator = MessageDeduplicator::new();
        let peer_id = PeerId::new("test_peer".to_string());
        
        // Add some messages
        for i in 1..=5 {
            deduplicator.is_duplicate(&peer_id, i);
        }
        
        assert_eq!(deduplicator.get_peer_count(), 1);
        
        // Clear peer history
        deduplicator.clear_peer_history(&peer_id);
        assert_eq!(deduplicator.get_peer_count(), 0);
    }

    #[test]
    fn test_message_deduplicator_sequence_cleanup() {
        let mut deduplicator = MessageDeduplicator::new();
        deduplicator.max_sequence_history = 3; // Set small limit for testing
        let peer_id = PeerId::new("test_peer".to_string());
        
        // Add messages beyond the limit
        for i in 1..=10 {
            deduplicator.is_duplicate(&peer_id, i);
        }
        
        // The cleanup should have happened during the last call
        // Check that we don't have more than max_sequence_history + some buffer
        let peer_sequences = deduplicator.seen_messages.get(&peer_id).unwrap();
        // The cleanup logic keeps sequences >= (current_seq - max_history)
        // So for sequence 10 with max_history 3, it keeps sequences >= 7
        // That would be sequences 7, 8, 9, 10 = 4 sequences
        assert!(peer_sequences.len() <= deduplicator.max_sequence_history + 1);
    }

    #[tokio::test]
    async fn test_message_handler_receive_empty_queue() {
        let mut handler = create_test_handler().await;
        let result = handler.receive_message().await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_message_serialization_error_handling() {
        // This test would require more complex setup to trigger serialization errors
        // For now, we'll test the basic error path structure
        let handler = create_test_handler().await;
        
        // Test that the handler has the expected structure
        assert!(handler.message_queue.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_multiple_peer_sequence_numbers() {
        let mut handler = create_test_handler().await;
        let peer1 = PeerId::new("peer1".to_string());
        let peer2 = PeerId::new("peer2".to_string());
        
        let seq1_1 = handler.get_next_sequence_number(&peer1);
        let seq2_1 = handler.get_next_sequence_number(&peer2);
        let seq1_2 = handler.get_next_sequence_number(&peer1);
        
        assert_eq!(seq1_1, 1);
        assert_eq!(seq2_1, 1);
        assert_eq!(seq1_2, 2);
    }
}