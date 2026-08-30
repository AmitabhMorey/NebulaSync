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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AuthState {
    Unauthenticated,
    Locked { username: String, pin_hash: String },
    Authenticated,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    pub auth_state: AuthState,
    pub my_username: String,
    pub my_peer_id: String,
    pub my_public_key_hex: String,
    pub my_private_seed_hex: String,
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
                    content: "Direct peer-to-peer session initialized. Key agreement completed via X25519 ECDH.".to_string(),
                    timestamp: "12:00 PM".to_string(),
                    is_outgoing: false,
                    is_encrypted: true,
                    sequence_number: 1,
                },
                ChatMessage {
                    id: "msg-2".to_string(),
                    sender: demo_peer.id.clone(),
                    content: "All messages and file streams are authenticated and encrypted end-to-end with AES-256-GCM.".to_string(),
                    timestamp: "12:00 PM".to_string(),
                    is_outgoing: false,
                    is_encrypted: true,
                    sequence_number: 2,
                },
            ],
        );

        Self {
            auth_state: AuthState::Unauthenticated,
            my_username: "Local Agent".to_string(),
            my_peer_id: format!("node-{}", &uuid::Uuid::new_v4().to_string()[..8]),
            my_public_key_hex: String::new(),
            my_private_seed_hex: String::new(),
            active_peer_id: Some(demo_peer.id.clone()),
            peers: vec![demo_peer],
            messages,
            transfers: Vec::new(),
            is_connect_modal_open: false,
            is_key_modal_open: false,
        }
    }
}
