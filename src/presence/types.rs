use serde::{Deserialize, Serialize};
use std::time::SystemTime;
use crate::messaging::types::PeerId;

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

#[derive(Debug, Clone)]
pub struct PeerPresence {
    pub peer_id: PeerId,
    pub status: PresenceStatus,
    pub last_seen: SystemTime,
    pub last_heartbeat: SystemTime,
}

impl PeerPresence {
    pub fn new(peer_id: PeerId, status: PresenceStatus) -> Self {
        let now = SystemTime::now();
        Self {
            peer_id,
            status,
            last_seen: now,
            last_heartbeat: now,
        }
    }
    
    pub fn update_heartbeat(&mut self) {
        self.last_heartbeat = SystemTime::now();
        self.last_seen = self.last_heartbeat;
    }
    
    pub fn update_status(&mut self, status: PresenceStatus) {
        self.status = status;
        self.last_seen = SystemTime::now();
    }
    
    pub fn is_online(&self, timeout_secs: u64) -> bool {
        let timeout = std::time::Duration::from_secs(timeout_secs);
        self.last_heartbeat.elapsed().unwrap_or(timeout) < timeout
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct HeartbeatMessage {
    pub peer_id: PeerId,
    pub status: PresenceStatus,
    pub timestamp: SystemTime,
}

impl HeartbeatMessage {
    pub fn new(peer_id: PeerId, status: PresenceStatus) -> Self {
        Self {
            peer_id,
            status,
            timestamp: SystemTime::now(),
        }
    }
}