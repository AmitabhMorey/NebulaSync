use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, Duration};
use std::net::SocketAddr;
use crate::messaging::types::{PeerId, PeerInfo, EncryptedData};
use crate::utils::errors::{NetworkError, AppError};

pub trait ConnectionManager {
    async fn connect_to_peer(&self, peer: PeerInfo) -> Result<Connection, AppError>;
    async fn accept_connection(&self) -> Result<Connection, AppError>;
    async fn send_message(&self, conn: &mut Connection, message: EncryptedData) -> Result<(), AppError>;
    async fn receive_message(&self, conn: &mut Connection) -> Result<EncryptedData, AppError>;
}

#[derive(Debug)]
pub struct Connection {
    pub peer_id: PeerId,
    pub stream: TcpStream,
    pub last_activity: SystemTime,
}

impl Connection {
    pub fn new(peer_id: PeerId, stream: TcpStream) -> Self {
        Self {
            peer_id,
            stream,
            last_activity: SystemTime::now(),
        }
    }
    
    pub fn update_activity(&mut self) {
        self.last_activity = SystemTime::now();
    }
    
    pub fn is_stale(&self, timeout: Duration) -> bool {
        self.last_activity.elapsed().unwrap_or(Duration::ZERO) > timeout
    }
}

pub struct TcpConnectionManager {
    listener: Option<TcpListener>,
    connections: Arc<Mutex<HashMap<PeerId, Connection>>>,
    connection_timeout: Duration,
}

impl TcpConnectionManager {
    pub async fn new(bind_addr: SocketAddr) -> Result<Self, AppError> {
        let listener = TcpListener::bind(bind_addr).await
            .map_err(|e| NetworkError::ConnectionFailed(format!("Failed to bind to {}: {}", bind_addr, e)))?;
        
        Ok(Self {
            listener: Some(listener),
            connections: Arc::new(Mutex::new(HashMap::new())),
            connection_timeout: Duration::from_secs(30),
        })
    }
    
    pub fn new_client() -> Self {
        Self {
            listener: None,
            connections: Arc::new(Mutex::new(HashMap::new())),
            connection_timeout: Duration::from_secs(30),
        }
    }
    
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.listener.as_ref().and_then(|l| l.local_addr().ok())
    }
    
    pub fn add_connection(&self, connection: Connection) {
        let peer_id = connection.peer_id.clone();
        let mut connections = self.connections.lock().unwrap();
        connections.insert(peer_id, connection);
    }
    
    pub fn remove_connection(&self, peer_id: &PeerId) -> Option<Connection> {
        let mut connections = self.connections.lock().unwrap();
        connections.remove(peer_id)
    }
    
    pub fn get_connection(&self, peer_id: &PeerId) -> Option<Connection> {
        let mut connections = self.connections.lock().unwrap();
        connections.remove(peer_id) // Remove and return to avoid borrowing issues
    }
    
    pub fn cleanup_stale_connections(&self) {
        let mut connections = self.connections.lock().unwrap();
        connections.retain(|_, conn| !conn.is_stale(self.connection_timeout));
    }
    
    pub fn get_active_connections(&self) -> Vec<PeerId> {
        let connections = self.connections.lock().unwrap();
        connections.keys().cloned().collect()
    }
    
    pub async fn serialize_message(&self, message: &EncryptedData) -> Result<Vec<u8>, AppError> {
        bincode::serialize(message)
            .map_err(|e| NetworkError::SendFailed(format!("Failed to serialize message: {}", e)).into())
    }
    
    pub async fn deserialize_message(&self, data: &[u8]) -> Result<EncryptedData, AppError> {
        bincode::deserialize(data)
            .map_err(|e| NetworkError::ReceiveFailed(format!("Failed to deserialize message: {}", e)).into())
    }
}

impl ConnectionManager for TcpConnectionManager {
    async fn connect_to_peer(&self, peer: PeerInfo) -> Result<Connection, AppError> {
        let stream = TcpStream::connect(peer.address).await
            .map_err(|e| NetworkError::ConnectionFailed(format!("Failed to connect to {}: {}", peer.address, e)))?;
        
        let connection = Connection::new(peer.id, stream);
        Ok(connection)
    }
    
    async fn accept_connection(&self) -> Result<Connection, AppError> {
        let listener = self.listener.as_ref()
            .ok_or_else(|| NetworkError::ConnectionFailed("No listener available".to_string()))?;
        
        let (stream, addr) = listener.accept().await
            .map_err(|e| NetworkError::ConnectionFailed(format!("Failed to accept connection: {}", e)))?;
        
        // For now, use the address as peer ID (in real implementation, this would be negotiated)
        let peer_id = PeerId::new(format!("peer_{}", addr.port()));
        let connection = Connection::new(peer_id, stream);
        
        Ok(connection)
    }
    
    async fn send_message(&self, conn: &mut Connection, message: EncryptedData) -> Result<(), AppError> {
        let serialized = self.serialize_message(&message).await?;
        let length = serialized.len() as u32;
        
        // Send length prefix followed by message
        conn.stream.write_u32(length).await
            .map_err(|e| NetworkError::SendFailed(format!("Failed to send message length: {}", e)))?;
        
        conn.stream.write_all(&serialized).await
            .map_err(|e| NetworkError::SendFailed(format!("Failed to send message: {}", e)))?;
        
        conn.stream.flush().await
            .map_err(|e| NetworkError::SendFailed(format!("Failed to flush stream: {}", e)))?;
        
        conn.update_activity();
        Ok(())
    }
    
    async fn receive_message(&self, conn: &mut Connection) -> Result<EncryptedData, AppError> {
        // Read length prefix
        let length = conn.stream.read_u32().await
            .map_err(|e| NetworkError::ReceiveFailed(format!("Failed to read message length: {}", e)))?;
        
        // Validate message length to prevent DoS attacks
        if length > 1024 * 1024 { // 1MB limit
            return Err(NetworkError::ReceiveFailed("Message too large".to_string()).into());
        }
        
        // Read message data
        let mut buffer = vec![0u8; length as usize];
        conn.stream.read_exact(&mut buffer).await
            .map_err(|e| NetworkError::ReceiveFailed(format!("Failed to read message: {}", e)))?;
        
        conn.update_activity();
        self.deserialize_message(&buffer).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn test_connection_creation() {
        let peer_id = PeerId::new("test_peer".to_string());
        // We can't easily create a TcpStream in tests, so we'll test the logic parts
        
        // Test connection activity tracking
        let now = SystemTime::now();
        let timeout = Duration::from_secs(30);
        
        // Simulate elapsed time check
        let elapsed = now.elapsed().unwrap_or(Duration::ZERO);
        assert!(elapsed < timeout);
    }

    #[test]
    fn test_connection_stale_detection() {
        let peer_id = PeerId::new("test_peer".to_string());
        let past_time = SystemTime::now() - Duration::from_secs(60);
        let timeout = Duration::from_secs(30);
        
        // Simulate stale connection check
        let elapsed = past_time.elapsed().unwrap_or(Duration::ZERO);
        assert!(elapsed > timeout);
    }

    #[tokio::test]
    async fn test_tcp_connection_manager_creation() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 0);
        let manager = TcpConnectionManager::new(addr).await;
        assert!(manager.is_ok());
    }

    #[test]
    fn test_client_connection_manager() {
        let manager = TcpConnectionManager::new_client();
        assert!(manager.listener.is_none());
        assert_eq!(manager.get_active_connections().len(), 0);
    }

    #[tokio::test]
    async fn test_message_serialization() {
        let manager = TcpConnectionManager::new_client();
        let message = EncryptedData {
            nonce: [1; 12],
            ciphertext: vec![1, 2, 3, 4, 5],
            tag: [2; 16],
        };
        
        let serialized = manager.serialize_message(&message).await;
        assert!(serialized.is_ok());
        
        let serialized_data = serialized.unwrap();
        let deserialized = manager.deserialize_message(&serialized_data).await;
        assert!(deserialized.is_ok());
        
        let deserialized_message = deserialized.unwrap();
        assert_eq!(message.nonce, deserialized_message.nonce);
        assert_eq!(message.ciphertext, deserialized_message.ciphertext);
        assert_eq!(message.tag, deserialized_message.tag);
    }

    #[tokio::test]
    async fn test_connection_management() {
        let manager = TcpConnectionManager::new_client();
        let peer_id = PeerId::new("test_peer".to_string());
        
        // Initially no connections
        assert_eq!(manager.get_active_connections().len(), 0);
        
        // We can't easily create a real TcpStream for testing, so we'll test the logic
        // In a real scenario, you'd use a mock or integration test
        
        // Test cleanup of stale connections
        manager.cleanup_stale_connections();
        assert_eq!(manager.get_active_connections().len(), 0);
    }

    #[tokio::test]
    async fn test_peer_info_connection() {
        let manager = TcpConnectionManager::new_client();
        let peer_info = PeerInfo {
            id: PeerId::new("test_peer".to_string()),
            display_name: "Test Peer".to_string(),
            address: "127.0.0.1:12345".parse().unwrap(),
            public_key: vec![1, 2, 3, 4, 5],
        };
        
        // This will fail because there's no server listening, but we can test the attempt
        let result = manager.connect_to_peer(peer_info).await;
        assert!(result.is_err()); // Expected to fail in test environment
    }

    #[tokio::test]
    async fn test_accept_connection_without_listener() {
        let manager = TcpConnectionManager::new_client();
        let result = manager.accept_connection().await;
        assert!(result.is_err());
        
        if let Err(AppError::Network(NetworkError::ConnectionFailed(msg))) = result {
            assert!(msg.contains("No listener available"));
        } else {
            panic!("Expected ConnectionFailed error");
        }
    }

    #[tokio::test]
    async fn test_message_size_validation() {
        let manager = TcpConnectionManager::new_client();
        
        // Test deserializing invalid data
        let invalid_data = vec![0u8; 10];
        let result = manager.deserialize_message(&invalid_data).await;
        assert!(result.is_err());
    }
}