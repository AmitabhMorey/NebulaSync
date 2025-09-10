use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tokio::sync::mpsc;
use tokio::time::{interval, Interval};
use crate::messaging::types::{PeerId, MessageType};
use crate::presence::types::{PresenceStatus, PeerPresence, HeartbeatMessage};
use crate::utils::errors::{AppError, NetworkError};

pub struct PresenceManager {
    own_peer_id: PeerId,
    own_status: PresenceStatus,
    peer_presence: Arc<Mutex<HashMap<PeerId, PeerPresence>>>,
    heartbeat_interval: Duration,
    presence_timeout: Duration,
    heartbeat_sender: mpsc::Sender<HeartbeatMessage>,
    heartbeat_receiver: mpsc::Receiver<HeartbeatMessage>,
    status_change_callbacks: Vec<Box<dyn Fn(PeerId, PresenceStatus) + Send + Sync>>,
}

impl PresenceManager {
    pub fn new(own_peer_id: PeerId) -> (Self, mpsc::Receiver<HeartbeatMessage>, mpsc::Sender<HeartbeatMessage>) {
        let (heartbeat_sender, outbound_receiver) = mpsc::channel(100);
        let (inbound_sender, heartbeat_receiver) = mpsc::channel(100);
        
        let manager = Self {
            own_peer_id,
            own_status: PresenceStatus::Online,
            peer_presence: Arc::new(Mutex::new(HashMap::new())),
            heartbeat_interval: Duration::from_secs(10),
            presence_timeout: Duration::from_secs(30),
            heartbeat_sender,
            heartbeat_receiver,
            status_change_callbacks: Vec::new(),
        };
        
        (manager, outbound_receiver, inbound_sender)
    }
    
    pub fn set_own_status(&mut self, status: PresenceStatus) {
        self.own_status = status;
    }
    
    pub fn get_own_status(&self) -> &PresenceStatus {
        &self.own_status
    }
    
    pub fn add_status_change_callback(&mut self, callback: Box<dyn Fn(PeerId, PresenceStatus) + Send + Sync>) {
        self.status_change_callbacks.push(callback);
    }
    
    pub async fn start_heartbeat_loop(&mut self) -> Result<(), AppError> {
        let mut heartbeat_timer = interval(self.heartbeat_interval);
        
        loop {
            tokio::select! {
                _ = heartbeat_timer.tick() => {
                    self.send_heartbeat().await?;
                }
                Some(heartbeat) = self.heartbeat_receiver.recv() => {
                    self.process_heartbeat(heartbeat).await?;
                }
                else => break,
            }
        }
        
        Ok(())
    }
    
    async fn send_heartbeat(&self) -> Result<(), AppError> {
        let heartbeat = HeartbeatMessage::new(self.own_peer_id.clone(), self.own_status.clone());
        
        self.heartbeat_sender.send(heartbeat).await
            .map_err(|e| NetworkError::SendFailed(format!("Failed to send heartbeat: {}", e)))?;
        
        Ok(())
    }
    
    async fn process_heartbeat(&mut self, heartbeat: HeartbeatMessage) -> Result<(), AppError> {
        let peer_id = heartbeat.peer_id.clone();
        let new_status = heartbeat.status.clone();
        
        let status_changed = {
            let mut presence_map = self.peer_presence.lock().unwrap();
            
            let status_changed = if let Some(presence) = presence_map.get_mut(&peer_id) {
                let old_status = presence.status.clone();
                presence.update_heartbeat();
                presence.update_status(new_status.clone());
                old_status != new_status
            } else {
                let presence = PeerPresence::new(peer_id.clone(), new_status.clone());
                presence_map.insert(peer_id.clone(), presence);
                true // New peer is always a status change
            };
            
            status_changed
        };
        
        // Notify callbacks if status changed
        if status_changed {
            for callback in &self.status_change_callbacks {
                callback(peer_id.clone(), new_status.clone());
            }
        }
        
        Ok(())
    }
    
    pub fn get_peer_status(&self, peer_id: &PeerId) -> Option<PresenceStatus> {
        let presence_map = self.peer_presence.lock().unwrap();
        presence_map.get(peer_id).map(|p| {
            if p.is_online(self.presence_timeout.as_secs()) {
                p.status.clone()
            } else {
                PresenceStatus::Offline
            }
        })
    }
    
    pub fn get_all_peer_statuses(&self) -> HashMap<PeerId, PresenceStatus> {
        let presence_map = self.peer_presence.lock().unwrap();
        let timeout_secs = self.presence_timeout.as_secs();
        
        presence_map.iter()
            .map(|(peer_id, presence)| {
                let status = if presence.is_online(timeout_secs) {
                    presence.status.clone()
                } else {
                    PresenceStatus::Offline
                };
                (peer_id.clone(), status)
            })
            .collect()
    }
    
    pub fn get_online_peers(&self) -> Vec<PeerId> {
        let presence_map = self.peer_presence.lock().unwrap();
        let timeout_secs = self.presence_timeout.as_secs();
        
        presence_map.iter()
            .filter(|(_, presence)| presence.is_online(timeout_secs))
            .map(|(peer_id, _)| peer_id.clone())
            .collect()
    }
    
    pub fn cleanup_offline_peers(&self) {
        let mut presence_map = self.peer_presence.lock().unwrap();
        let timeout_secs = self.presence_timeout.as_secs();
        
        presence_map.retain(|_, presence| presence.is_online(timeout_secs));
    }
    
    pub fn force_peer_offline(&self, peer_id: &PeerId) {
        let mut presence_map = self.peer_presence.lock().unwrap();
        if let Some(presence) = presence_map.get_mut(peer_id) {
            presence.update_status(PresenceStatus::Offline);
        }
    }
    
    pub fn get_peer_count(&self) -> usize {
        let presence_map = self.peer_presence.lock().unwrap();
        presence_map.len()
    }
    
    pub fn get_online_peer_count(&self) -> usize {
        self.get_online_peers().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn test_presence_manager_creation() {
        let peer_id = PeerId::new("test_peer".to_string());
        let (manager, _outbound_rx, _inbound_tx) = PresenceManager::new(peer_id.clone());
        
        assert_eq!(manager.own_peer_id, peer_id);
        assert_eq!(manager.own_status, PresenceStatus::Online);
        assert_eq!(manager.get_peer_count(), 0);
    }

    #[test]
    fn test_own_status_management() {
        let peer_id = PeerId::new("test_peer".to_string());
        let (mut manager, _outbound_rx, _inbound_tx) = PresenceManager::new(peer_id);
        
        assert_eq!(manager.get_own_status(), &PresenceStatus::Online);
        
        manager.set_own_status(PresenceStatus::Away);
        assert_eq!(manager.get_own_status(), &PresenceStatus::Away);
    }

    #[tokio::test]
    async fn test_heartbeat_processing() {
        let own_peer_id = PeerId::new("own_peer".to_string());
        let other_peer_id = PeerId::new("other_peer".to_string());
        let (mut manager, _outbound_rx, _inbound_tx) = PresenceManager::new(own_peer_id);
        
        let heartbeat = HeartbeatMessage::new(other_peer_id.clone(), PresenceStatus::Online);
        let result = manager.process_heartbeat(heartbeat).await;
        
        assert!(result.is_ok());
        assert_eq!(manager.get_peer_count(), 1);
        assert_eq!(manager.get_peer_status(&other_peer_id), Some(PresenceStatus::Online));
    }

    #[test]
    fn test_status_change_callback() {
        let own_peer_id = PeerId::new("own_peer".to_string());
        let (mut manager, _outbound_rx, _inbound_tx) = PresenceManager::new(own_peer_id);
        
        let callback_called = Arc::new(AtomicBool::new(false));
        let callback_called_clone = callback_called.clone();
        
        manager.add_status_change_callback(Box::new(move |_peer_id, _status| {
            callback_called_clone.store(true, Ordering::SeqCst);
        }));
        
        assert_eq!(manager.status_change_callbacks.len(), 1);
    }

    #[test]
    fn test_peer_status_queries() {
        let own_peer_id = PeerId::new("own_peer".to_string());
        let (manager, _outbound_rx, _inbound_tx) = PresenceManager::new(own_peer_id);
        
        // Initially no peers
        assert_eq!(manager.get_all_peer_statuses().len(), 0);
        assert_eq!(manager.get_online_peers().len(), 0);
        assert_eq!(manager.get_online_peer_count(), 0);
    }

    #[test]
    fn test_force_peer_offline() {
        let own_peer_id = PeerId::new("own_peer".to_string());
        let other_peer_id = PeerId::new("other_peer".to_string());
        let (manager, _outbound_rx, _inbound_tx) = PresenceManager::new(own_peer_id);
        
        // Add a peer manually
        {
            let mut presence_map = manager.peer_presence.lock().unwrap();
            let presence = PeerPresence::new(other_peer_id.clone(), PresenceStatus::Online);
            presence_map.insert(other_peer_id.clone(), presence);
        }
        
        assert_eq!(manager.get_peer_status(&other_peer_id), Some(PresenceStatus::Online));
        
        manager.force_peer_offline(&other_peer_id);
        assert_eq!(manager.get_peer_status(&other_peer_id), Some(PresenceStatus::Offline));
    }

    #[test]
    fn test_cleanup_offline_peers() {
        let own_peer_id = PeerId::new("own_peer".to_string());
        let other_peer_id = PeerId::new("other_peer".to_string());
        let (manager, _outbound_rx, _inbound_tx) = PresenceManager::new(own_peer_id);
        
        // Add a peer manually with old timestamp
        {
            let mut presence_map = manager.peer_presence.lock().unwrap();
            let mut presence = PeerPresence::new(other_peer_id.clone(), PresenceStatus::Online);
            presence.last_heartbeat = SystemTime::now() - Duration::from_secs(60); // Old heartbeat
            presence_map.insert(other_peer_id.clone(), presence);
        }
        
        assert_eq!(manager.get_peer_count(), 1);
        manager.cleanup_offline_peers();
        assert_eq!(manager.get_peer_count(), 0);
    }
}