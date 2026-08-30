use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PeerStatus {
    Online,
    Away,
    Busy,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TransferStatus {
    Pending,
    Transferring,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub sender: String,
    pub content: String,
    pub timestamp: String,
    pub is_outgoing: bool,
    pub is_encrypted: bool,
    pub sequence_number: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeerItem {
    pub id: String,
    pub display_name: String,
    pub status: PeerStatus,
    pub public_key_hex: String,
    pub unread_count: usize,
    pub is_connected: bool,
    pub sas_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileTransferItem {
    pub id: String,
    pub filename: String,
    pub size_formatted: String,
    pub progress: f64,
    pub is_upload: bool,
    pub status: TransferStatus,
    pub peer_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    pub my_username: String,
    pub my_peer_id: String,
    pub my_public_key_hex: String,
    pub active_peer_id: Option<String>,
    pub peers: Vec<PeerItem>,
    pub messages: HashMap<String, Vec<ChatMessage>>,
    pub transfers: Vec<FileTransferItem>,
    pub is_connect_modal_open: bool,
    pub is_key_modal_open: bool,
}

impl Default for AppState {
    fn default() -> Self {
        let mut messages = HashMap::new();
        
        let demo_peer = PeerItem {
            id: "peer-nebula-echo".to_string(),
            display_name: "Nebula Echo (E2EE Relay)".to_string(),
            status: PeerStatus::Online,
            public_key_hex: "d85d2622458520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba18f".to_string(),
            unread_count: 0,
            is_connected: true,
            sas_code: Some("849201".to_string()),
        };

        messages.insert(
            demo_peer.id.clone(),
            vec![
                ChatMessage {
                    id: "msg-1".to_string(),
                    sender: demo_peer.id.clone(),
                    content: "Welcome to NebulaSync WebAssembly! Your end-to-end encrypted session is active.".to_string(),
                    timestamp: "Just now".to_string(),
                    is_outgoing: false,
                    is_encrypted: true,
                    sequence_number: 1,
                },
                ChatMessage {
                    id: "msg-2".to_string(),
                    sender: demo_peer.id.clone(),
                    content: "Messages sent here are encrypted via X25519 ECDH + AES-256-GCM directly in your browser's WebAssembly sandbox.".to_string(),
                    timestamp: "Just now".to_string(),
                    is_outgoing: false,
                    is_encrypted: true,
                    sequence_number: 2,
                },
            ],
        );

        Self {
            my_username: "Local Agent".to_string(),
            my_peer_id: format!("node-{}", &uuid::Uuid::new_v4().to_string()[..8]),
            my_public_key_hex: String::new(),
            active_peer_id: Some(demo_peer.id.clone()),
            peers: vec![demo_peer],
            messages,
            transfers: vec![
                FileTransferItem {
                    id: "tx-1".to_string(),
                    filename: "security_whitepaper.pdf".to_string(),
                    size_formatted: "2.4 MB".to_string(),
                    progress: 1.0,
                    is_upload: false,
                    status: TransferStatus::Completed,
                    peer_id: "peer-nebula-echo".to_string(),
                }
            ],
            is_connect_modal_open: false,
            is_key_modal_open: false,
        }
    }
}
