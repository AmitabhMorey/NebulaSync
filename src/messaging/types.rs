use serde::{Deserialize, Serialize};
use std::time::SystemTime;
use std::net::SocketAddr;
use uuid::Uuid;

#[derive(Debug, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct PeerId(pub String);

impl PeerId {
    pub fn new(id: String) -> Self {
        Self(id)
    }
    
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for PeerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerInfo {
    pub id: PeerId,
    pub display_name: String,
    pub address: SocketAddr,
    pub public_key: Vec<u8>,
}

#[derive(Debug)]
pub struct Connection {
    pub peer_id: PeerId,
    pub stream: tokio::net::TcpStream,
    pub last_activity: SystemTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedData {
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
    pub tag: [u8; 16],
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum MessageType {
    Text { 
        content: String, 
        timestamp: SystemTime 
    },
    FileTransfer { 
        metadata: FileMetadata, 
        chunk_data: Option<Vec<u8>> 
    },
    Heartbeat { 
        status: PresenceStatus 
    },
    Authentication { 
        challenge: Vec<u8>, 
        response: Option<Vec<u8>> 
    },
    KeyExchange { 
        public_key: Vec<u8> 
    },
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Message {
    pub id: Uuid,
    pub sender: PeerId,
    pub recipient: PeerId,
    pub message_type: MessageType,
    pub sequence_number: u64,
}

impl Message {
    pub fn new(sender: PeerId, recipient: PeerId, message_type: MessageType, sequence_number: u64) -> Self {
        Self {
            id: Uuid::new_v4(),
            sender,
            recipient,
            message_type,
            sequence_number,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FileMetadata {
    pub name: String,
    pub size: u64,
    pub hash: [u8; 32], // SHA-256
    pub chunk_count: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum PresenceStatus {
    Online,
    Away,
    Busy,
    Offline,
}

impl std::fmt::Display for PresenceStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PresenceStatus::Online => write!(f, "Online"),
            PresenceStatus::Away => write!(f, "Away"),
            PresenceStatus::Busy => write!(f, "Busy"),
            PresenceStatus::Offline => write!(f, "Offline"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn test_peer_id_creation() {
        let id = PeerId::new("test_peer".to_string());
        assert_eq!(id.as_str(), "test_peer");
        assert_eq!(id.to_string(), "test_peer");
    }

    #[test]
    fn test_peer_id_serialization() {
        let id = PeerId::new("test_peer".to_string());
        let serialized = bincode::serialize(&id).unwrap();
        let deserialized: PeerId = bincode::deserialize(&serialized).unwrap();
        assert_eq!(id, deserialized);
    }

    #[test]
    fn test_peer_info_serialization() {
        let peer_info = PeerInfo {
            id: PeerId::new("test_peer".to_string()),
            display_name: "Test Peer".to_string(),
            address: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080),
            public_key: vec![1, 2, 3, 4, 5],
        };

        let serialized = bincode::serialize(&peer_info).unwrap();
        let deserialized: PeerInfo = bincode::deserialize(&serialized).unwrap();
        
        assert_eq!(peer_info.id, deserialized.id);
        assert_eq!(peer_info.display_name, deserialized.display_name);
        assert_eq!(peer_info.address, deserialized.address);
        assert_eq!(peer_info.public_key, deserialized.public_key);
    }

    #[test]
    fn test_encrypted_data_serialization() {
        let encrypted_data = EncryptedData {
            nonce: [1; 12],
            ciphertext: vec![1, 2, 3, 4, 5],
            tag: [2; 16],
        };

        let serialized = bincode::serialize(&encrypted_data).unwrap();
        let deserialized: EncryptedData = bincode::deserialize(&serialized).unwrap();
        
        assert_eq!(encrypted_data.nonce, deserialized.nonce);
        assert_eq!(encrypted_data.ciphertext, deserialized.ciphertext);
        assert_eq!(encrypted_data.tag, deserialized.tag);
    }

    #[test]
    fn test_message_creation() {
        let sender = PeerId::new("sender".to_string());
        let recipient = PeerId::new("recipient".to_string());
        let message_type = MessageType::Text {
            content: "Hello, World!".to_string(),
            timestamp: SystemTime::now(),
        };

        let message = Message::new(sender.clone(), recipient.clone(), message_type, 1);
        
        assert_eq!(message.sender, sender);
        assert_eq!(message.recipient, recipient);
        assert_eq!(message.sequence_number, 1);
        assert!(!message.id.is_nil());
    }

    #[test]
    fn test_message_serialization() {
        let sender = PeerId::new("sender".to_string());
        let recipient = PeerId::new("recipient".to_string());
        let message_type = MessageType::Text {
            content: "Hello, World!".to_string(),
            timestamp: SystemTime::now(),
        };

        let message = Message::new(sender, recipient, message_type, 1);
        
        let serialized = bincode::serialize(&message).unwrap();
        let deserialized: Message = bincode::deserialize(&serialized).unwrap();
        
        assert_eq!(message.id, deserialized.id);
        assert_eq!(message.sender, deserialized.sender);
        assert_eq!(message.recipient, deserialized.recipient);
        assert_eq!(message.sequence_number, deserialized.sequence_number);
    }

    #[test]
    fn test_presence_status_display() {
        assert_eq!(PresenceStatus::Online.to_string(), "Online");
        assert_eq!(PresenceStatus::Away.to_string(), "Away");
        assert_eq!(PresenceStatus::Busy.to_string(), "Busy");
        assert_eq!(PresenceStatus::Offline.to_string(), "Offline");
    }

    #[test]
    fn test_file_metadata_serialization() {
        let metadata = FileMetadata {
            name: "test.txt".to_string(),
            size: 1024,
            hash: [1; 32],
            chunk_count: 10,
        };

        let serialized = bincode::serialize(&metadata).unwrap();
        let deserialized: FileMetadata = bincode::deserialize(&serialized).unwrap();
        
        assert_eq!(metadata.name, deserialized.name);
        assert_eq!(metadata.size, deserialized.size);
        assert_eq!(metadata.hash, deserialized.hash);
        assert_eq!(metadata.chunk_count, deserialized.chunk_count);
    }
}