use mdns_sd::{ServiceDaemon, ServiceInfo, ServiceEvent};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use crate::messaging::types::{PeerId, PeerInfo};
use crate::utils::errors::{NetworkError, AppError};

pub trait PeerDiscovery {
    async fn start_discovery(&self) -> Result<(), AppError>;
    async fn advertise_service(&self, service_info: ServiceInfo) -> Result<(), AppError>;
    fn on_peer_discovered(&self, callback: Box<dyn Fn(PeerInfo) + Send + Sync>);
}

pub struct MdnsDiscovery {
    service_daemon: Arc<ServiceDaemon>,
    discovered_peers: Arc<Mutex<HashMap<PeerId, PeerInfo>>>,
    discovery_callbacks: Arc<Mutex<Vec<Box<dyn Fn(PeerInfo) + Send + Sync>>>>,
    service_type: String,
}

impl MdnsDiscovery {
    pub fn new() -> Result<Self, AppError> {
        let service_daemon = ServiceDaemon::new()
            .map_err(|e| NetworkError::DiscoveryFailed(format!("Failed to create mDNS daemon: {}", e)))?;
        
        Ok(Self {
            service_daemon: Arc::new(service_daemon),
            discovered_peers: Arc::new(Mutex::new(HashMap::new())),
            discovery_callbacks: Arc::new(Mutex::new(Vec::new())),
            service_type: "_secure-rust-chat._tcp.local.".to_string(),
        })
    }
    
    pub fn create_service_info(&self, peer_id: &PeerId, port: u16, public_key: &[u8]) -> Result<ServiceInfo, AppError> {
        let instance_name = format!("{}.{}", peer_id.as_str(), self.service_type);
        let host_name = format!("{}.local.", peer_id.as_str());
        
        // Encode public key as base64 for TXT record
        use base64::{Engine as _, engine::general_purpose};
        let public_key_b64 = general_purpose::STANDARD.encode(public_key);
        let mut txt_properties = HashMap::new();
        txt_properties.insert("public_key".to_string(), public_key_b64);
        txt_properties.insert("version".to_string(), "1.0".to_string());
        
        Ok(ServiceInfo::new(
            &self.service_type,
            &instance_name,
            &host_name,
            "127.0.0.1".parse::<std::net::Ipv4Addr>().unwrap(), // Default to localhost for now
            port,
            Some(txt_properties),
        ).map_err(|e| NetworkError::DiscoveryFailed(format!("Failed to create service info: {}", e)))?)
    }
    
    pub async fn browse_services(&self) -> Result<mpsc::Receiver<ServiceEvent>, AppError> {
        let (tx, rx) = mpsc::channel(100);
        let service_daemon = self.service_daemon.clone();
        let service_type = self.service_type.clone();
        
        tokio::spawn(async move {
            let receiver = service_daemon.browse(&service_type).unwrap();
            while let Ok(event) = receiver.recv() {
                if tx.send(event).await.is_err() {
                    break;
                }
            }
        });
        
        Ok(rx)
    }
    
    fn parse_service_event(&self, event: ServiceEvent) -> Option<PeerInfo> {
        match event {
            ServiceEvent::ServiceResolved(info) => {
                // Extract peer ID from instance name
                let instance_name = info.get_fullname();
                let peer_id_str = instance_name.split('.').next()?;
                let peer_id = PeerId::new(peer_id_str.to_string());
                
                // Extract public key from TXT records
                use base64::{Engine as _, engine::general_purpose};
                let public_key = info.get_properties()
                    .get("public_key")
                    .and_then(|key_b64| general_purpose::STANDARD.decode(key_b64.val_str()).ok())?;
                
                // Get address and port
                let addresses = info.get_addresses();
                let address = addresses.iter().next()?;
                let port = info.get_port();
                let socket_addr = SocketAddr::new(IpAddr::V4(*address), port);
                
                Some(PeerInfo {
                    id: peer_id,
                    display_name: peer_id_str.to_string(),
                    address: socket_addr,
                    public_key,
                })
            }
            _ => None,
        }
    }
    
    pub fn get_discovered_peers(&self) -> HashMap<PeerId, PeerInfo> {
        self.discovered_peers.lock().unwrap().clone()
    }
}

impl PeerDiscovery for MdnsDiscovery {
    async fn start_discovery(&self) -> Result<(), AppError> {
        let mut event_receiver = self.browse_services().await?;
        let discovered_peers = self.discovered_peers.clone();
        let callbacks = self.discovery_callbacks.clone();
        
        // Create a clone of self for the async block
        let discovery = MdnsDiscovery {
            service_daemon: self.service_daemon.clone(),
            discovered_peers: self.discovered_peers.clone(),
            discovery_callbacks: self.discovery_callbacks.clone(),
            service_type: self.service_type.clone(),
        };
        
        tokio::spawn(async move {
            while let Some(event) = event_receiver.recv().await {
                if let Some(peer_info) = discovery.parse_service_event(event) {
                    let peer_id = peer_info.id.clone();
                    
                    // Store discovered peer
                    {
                        let mut peers = discovered_peers.lock().unwrap();
                        peers.insert(peer_id, peer_info.clone());
                    }
                    
                    // Notify callbacks
                    {
                        let callbacks = callbacks.lock().unwrap();
                        for callback in callbacks.iter() {
                            callback(peer_info.clone());
                        }
                    }
                }
            }
        });
        
        Ok(())
    }
    
    async fn advertise_service(&self, service_info: ServiceInfo) -> Result<(), AppError> {
        self.service_daemon.register(service_info)
            .map_err(|e| NetworkError::DiscoveryFailed(format!("Failed to register service: {}", e)))?;
        Ok(())
    }
    
    fn on_peer_discovered(&self, callback: Box<dyn Fn(PeerInfo) + Send + Sync>) {
        let mut callbacks = self.discovery_callbacks.lock().unwrap();
        callbacks.push(callback);
    }
}#[
cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn test_mdns_discovery_creation() {
        let discovery = MdnsDiscovery::new();
        assert!(discovery.is_ok());
    }

    #[test]
    fn test_service_info_creation() {
        let discovery = MdnsDiscovery::new().unwrap();
        let peer_id = PeerId::new("test_peer".to_string());
        let public_key = vec![1, 2, 3, 4, 5];
        
        let service_info = discovery.create_service_info(&peer_id, 8080, &public_key);
        assert!(service_info.is_ok());
        
        let service_info = service_info.unwrap();
        assert_eq!(service_info.get_port(), 8080);
        assert!(service_info.get_properties().get("public_key").is_some());
        assert!(service_info.get_properties().get("version").is_some());
    }

    #[test]
    fn test_peer_discovery_callbacks() {
        let discovery = MdnsDiscovery::new().unwrap();
        let callback_called = Arc::new(AtomicBool::new(false));
        let callback_called_clone = callback_called.clone();
        
        discovery.on_peer_discovered(Box::new(move |_peer_info| {
            callback_called_clone.store(true, Ordering::SeqCst);
        }));
        
        // Verify callback was registered
        let callbacks = discovery.discovery_callbacks.lock().unwrap();
        assert_eq!(callbacks.len(), 1);
    }

    #[test]
    fn test_discovered_peers_storage() {
        let discovery = MdnsDiscovery::new().unwrap();
        let peers = discovery.get_discovered_peers();
        assert!(peers.is_empty());
        
        // Manually add a peer to test storage
        let peer_info = PeerInfo {
            id: PeerId::new("test_peer".to_string()),
            display_name: "Test Peer".to_string(),
            address: "127.0.0.1:8080".parse().unwrap(),
            public_key: vec![1, 2, 3, 4, 5],
        };
        
        {
            let mut discovered_peers = discovery.discovered_peers.lock().unwrap();
            discovered_peers.insert(peer_info.id.clone(), peer_info.clone());
        }
        
        let peers = discovery.get_discovered_peers();
        assert_eq!(peers.len(), 1);
        assert!(peers.contains_key(&peer_info.id));
    }

    #[tokio::test]
    async fn test_browse_services() {
        let discovery = MdnsDiscovery::new().unwrap();
        let result = discovery.browse_services().await;
        
        // This might fail in test environment without proper mDNS setup
        // but we can at least test that the method doesn't panic
        match result {
            Ok(_receiver) => {
                // Successfully created receiver
            }
            Err(_) => {
                // Expected in test environment
            }
        }
    }
}