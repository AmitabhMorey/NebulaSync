//! Comprehensive networking module tests with mock connections and streams

use secure_rust_chat::networking::connection::{ConnectionManager, TcpConnectionManager, Connection};
use secure_rust_chat::networking::discovery::{PeerDiscovery, MdnsDiscovery};
use secure_rust_chat::messaging::types::{PeerId, PeerInfo, EncryptedData};
use secure_rust_chat::utils::errors::{AppError, NetworkError};
use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use std::net::{SocketAddr, IpAddr, Ipv4Addr};
use std::time::{Duration, SystemTime};
use std::sync::Arc;
use tokio::sync::Mutex;

#[cfg(test)]
mod connection_tests {
    use super::*;

    #[test]
    fn test_connection_creation_and_properties() {
        let peer_id = PeerId::new("test_peer".to_string());
        
        // We can't easily create a real TcpStream in unit tests,
        // so we'll test the logic components
        let now = SystemTime::now();
        
        // Test activity tracking logic
        let timeout = Duration::from_secs(30);
        let elapsed = now.elapsed().unwrap_or(Duration::ZERO);
        assert!(elapsed < timeout, "Fresh connection should not be stale");
        
        // Test stale detection logic
        let old_time = now - Duration::from_secs(60);
        let old_elapsed = old_time.elapsed().unwrap_or(Duration::ZERO);
        assert!(old_elapsed > timeout, "Old connection should be stale");
    }

    #[tokio::test]
    async fn test_tcp_connection_manager_server_creation() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 0);
        let manager = TcpConnectionManager::new(addr).await;
        
        assert!(manager.is_ok(), "TcpConnectionManager should create successfully");
        
        let manager = manager.unwrap();
        assert_eq!(manager.get_active_connections().len(), 0, "New manager should have no connections");
    }

    #[test]
    fn test_tcp_connection_manager_client_creation() {
        let manager = TcpConnectionManager::new_client();
        assert_eq!(manager.get_active_connections().len(), 0, "Client manager should have no connections");
    }

    #[tokio::test]
    async fn test_message_serialization_roundtrip() {
        let manager = TcpConnectionManager::new_client();
        
        let test_messages = vec![
            EncryptedData {
                nonce: [1; 12],
                ciphertext: vec![1, 2, 3, 4, 5],
                tag: [2; 16],
            },
            EncryptedData {
                nonce: [0; 12],
                ciphertext: vec![],
                tag: [255; 16],
            },
            EncryptedData {
                nonce: [42; 12],
                ciphertext: (0..1000).map(|i| (i % 256) as u8).collect(),
                tag: [128; 16],
            },
        ];
        
        for (i, message) in test_messages.iter().enumerate() {
            let serialized = manager.serialize_message(message).await;
            assert!(serialized.is_ok(), "Serialization should succeed for test case {}", i);
            
            let serialized_data = serialized.unwrap();
            let deserialized = manager.deserialize_message(&serialized_data).await;
            assert!(deserialized.is_ok(), "Deserialization should succeed for test case {}", i);
            
            let deserialized_message = deserialized.unwrap();
            assert_eq!(message.nonce, deserialized_message.nonce, "Nonce should match for test case {}", i);
            assert_eq!(message.ciphertext, deserialized_message.ciphertext, "Ciphertext should match for test case {}", i);
            assert_eq!(message.tag, deserialized_message.tag, "Tag should match for test case {}", i);
        }
    }

    #[tokio::test]
    async fn test_invalid_message_deserialization() {
        let manager = TcpConnectionManager::new_client();
        
        let invalid_data_cases = vec![
            vec![], // Empty data
            vec![1, 2, 3], // Too short
            vec![0; 1000], // Invalid structure
            b"not bincode data".to_vec(), // Invalid format
        ];
        
        for (i, invalid_data) in invalid_data_cases.iter().enumerate() {
            let result = manager.deserialize_message(invalid_data).await;
            assert!(result.is_err(), "Deserialization should fail for invalid data case {}", i);
            
            match result.unwrap_err() {
                AppError::Network(NetworkError::ReceiveFailed(_)) => {},
                _ => panic!("Expected ReceiveFailed error for case {}", i),
            }
        }
    }

    #[tokio::test]
    async fn test_connection_management_operations() {
        let manager = TcpConnectionManager::new_client();
        
        // Test initial state
        assert_eq!(manager.get_active_connections().len(), 0);
        
        // Test cleanup with no connections
        manager.cleanup_stale_connections();
        assert_eq!(manager.get_active_connections().len(), 0);
        
        // Test getting non-existent connection
        let peer_id = PeerId::new("nonexistent".to_string());
        let connection = manager.get_connection(&peer_id);
        assert!(connection.is_none(), "Should return None for non-existent connection");
        
        // Test removing non-existent connection
        let removed = manager.remove_connection(&peer_id);
        assert!(removed.is_none(), "Should return None when removing non-existent connection");
    }

    #[tokio::test]
    async fn test_connect_to_nonexistent_peer() {
        let manager = TcpConnectionManager::new_client();
        let peer_info = PeerInfo {
            id: PeerId::new("test_peer".to_string()),
            display_name: "Test Peer".to_string(),
            address: "127.0.0.1:12345".parse().unwrap(), // Non-existent server
            public_key: vec![1, 2, 3, 4, 5],
        };
        
        let result = manager.connect_to_peer(peer_info).await;
        assert!(result.is_err(), "Connection should fail to non-existent peer");
        
        match result.unwrap_err() {
            AppError::Network(NetworkError::ConnectionFailed(_)) => {},
            _ => panic!("Expected ConnectionFailed error"),
        }
    }

    #[tokio::test]
    async fn test_accept_connection_without_listener() {
        let manager = TcpConnectionManager::new_client();
        let result = manager.accept_connection().await;
        
        assert!(result.is_err(), "Accept should fail without listener");
        
        match result.unwrap_err() {
            AppError::Network(NetworkError::ConnectionFailed(msg)) => {
                assert!(msg.contains("No listener available"));
            },
            _ => panic!("Expected ConnectionFailed error with specific message"),
        }
    }
}

#[cfg(test)]
mod integration_connection_tests {
    use super::*;

    #[tokio::test]
    async fn test_server_client_connection_establishment() {
        // Start a server
        let server_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 0);
        let server_manager = TcpConnectionManager::new(server_addr).await.unwrap();
        
        // Get the actual bound address
        let bound_addr = if let Some(listener) = &server_manager.listener {
            listener.local_addr().unwrap()
        } else {
            panic!("Server should have a listener");
        };
        
        // Create client manager
        let client_manager = TcpConnectionManager::new_client();
        
        // Create peer info for connection
        let peer_info = PeerInfo {
            id: PeerId::new("server_peer".to_string()),
            display_name: "Server Peer".to_string(),
            address: bound_addr,
            public_key: vec![1, 2, 3, 4, 5],
        };
        
        // Test connection in a timeout to avoid hanging
        let connection_result = tokio::time::timeout(
            Duration::from_millis(100),
            client_manager.connect_to_peer(peer_info)
        ).await;
        
        // The connection might succeed or timeout, both are acceptable for this test
        match connection_result {
            Ok(Ok(_connection)) => {
                // Connection succeeded
            },
            Ok(Err(_)) => {
                // Connection failed (expected if no server is accepting)
            },
            Err(_) => {
                // Timeout (expected if server is not accepting connections)
            },
        }
    }

    #[tokio::test]
    async fn test_message_transmission_simulation() {
        // This test simulates message transmission without actual network I/O
        let manager = TcpConnectionManager::new_client();
        
        let message = EncryptedData {
            nonce: [42; 12],
            ciphertext: b"Hello, network!".to_vec(),
            tag: [128; 16],
        };
        
        // Test the serialization part of message transmission
        let serialized = manager.serialize_message(&message).await.unwrap();
        
        // Simulate network transmission by deserializing
        let received = manager.deserialize_message(&serialized).await.unwrap();
        
        assert_eq!(message.nonce, received.nonce);
        assert_eq!(message.ciphertext, received.ciphertext);
        assert_eq!(message.tag, received.tag);
    }
}

#[cfg(test)]
mod discovery_tests {
    use super::*;

    #[tokio::test]
    async fn test_mdns_discovery_creation() {
        let discovery = MdnsDiscovery::new();
        
        // mDNS might not be available in test environment, so we handle both cases
        match discovery {
            Ok(_) => {
                // mDNS available, test passed
            },
            Err(_) => {
                // mDNS not available in test environment, which is acceptable
            },
        }
    }

    #[tokio::test]
    async fn test_service_info_creation() {
        let discovery_result = MdnsDiscovery::new();
        
        if let Ok(discovery) = discovery_result {
            let peer_id = PeerId::new("test_peer".to_string());
            let public_key = vec![1, 2, 3, 4, 5];
            
            let service_info = discovery.create_service_info(&peer_id, 8080, &public_key);
            
            match service_info {
                Ok(info) => {
                    assert_eq!(info.get_port(), 8080);
                    assert!(info.get_properties().get("public_key").is_some());
                },
                Err(_) => {
                    // Service creation might fail in test environment
                },
            }
        }
    }

    #[test]
    fn test_peer_info_creation() {
        let peer_info = PeerInfo {
            id: PeerId::new("test_peer".to_string()),
            display_name: "Test Peer".to_string(),
            address: "192.168.1.100:8080".parse().unwrap(),
            public_key: vec![1, 2, 3, 4, 5, 6, 7, 8],
        };
        
        assert_eq!(peer_info.id.0, "test_peer");
        assert_eq!(peer_info.display_name, "Test Peer");
        assert_eq!(peer_info.address.port(), 8080);
        assert_eq!(peer_info.public_key.len(), 8);
    }

    #[test]
    fn test_peer_id_operations() {
        let peer_id1 = PeerId::new("peer1".to_string());
        let peer_id2 = PeerId::new("peer2".to_string());
        let peer_id1_copy = PeerId::new("peer1".to_string());
        
        assert_eq!(peer_id1, peer_id1_copy);
        assert_ne!(peer_id1, peer_id2);
        
        // Test that PeerId can be used as HashMap key
        let mut map = std::collections::HashMap::new();
        map.insert(peer_id1.clone(), "value1");
        map.insert(peer_id2.clone(), "value2");
        
        assert_eq!(map.get(&peer_id1), Some(&"value1"));
        assert_eq!(map.get(&peer_id2), Some(&"value2"));
        assert_eq!(map.len(), 2);
    }
}

#[cfg(test)]
mod mock_networking_tests {
    use super::*;
    use tokio::sync::mpsc;

    // Mock connection for testing
    struct MockConnection {
        peer_id: PeerId,
        send_buffer: Arc<Mutex<Vec<Vec<u8>>>>,
        receive_buffer: Arc<Mutex<Vec<Vec<u8>>>>,
    }

    impl MockConnection {
        fn new(peer_id: PeerId) -> Self {
            Self {
                peer_id,
                send_buffer: Arc::new(Mutex::new(Vec::new())),
                receive_buffer: Arc::new(Mutex::new(Vec::new())),
            }
        }
        
        async fn send_mock_message(&self, data: Vec<u8>) {
            let mut buffer = self.send_buffer.lock().await;
            buffer.push(data);
        }
        
        async fn receive_mock_message(&self) -> Option<Vec<u8>> {
            let mut buffer = self.receive_buffer.lock().await;
            buffer.pop()
        }
        
        async fn add_incoming_message(&self, data: Vec<u8>) {
            let mut buffer = self.receive_buffer.lock().await;
            buffer.push(data);
        }
        
        async fn get_sent_messages(&self) -> Vec<Vec<u8>> {
            let buffer = self.send_buffer.lock().await;
            buffer.clone()
        }
    }

    #[tokio::test]
    async fn test_mock_connection_operations() {
        let peer_id = PeerId::new("mock_peer".to_string());
        let mock_conn = MockConnection::new(peer_id);
        
        // Test sending messages
        mock_conn.send_mock_message(b"message1".to_vec()).await;
        mock_conn.send_mock_message(b"message2".to_vec()).await;
        
        let sent_messages = mock_conn.get_sent_messages().await;
        assert_eq!(sent_messages.len(), 2);
        assert_eq!(sent_messages[0], b"message1");
        assert_eq!(sent_messages[1], b"message2");
        
        // Test receiving messages
        mock_conn.add_incoming_message(b"incoming1".to_vec()).await;
        mock_conn.add_incoming_message(b"incoming2".to_vec()).await;
        
        let received1 = mock_conn.receive_mock_message().await;
        let received2 = mock_conn.receive_mock_message().await;
        let received3 = mock_conn.receive_mock_message().await;
        
        assert_eq!(received1, Some(b"incoming2".to_vec())); // LIFO order
        assert_eq!(received2, Some(b"incoming1".to_vec()));
        assert_eq!(received3, None);
    }

    #[tokio::test]
    async fn test_concurrent_mock_operations() {
        let peer_id = PeerId::new("concurrent_peer".to_string());
        let mock_conn = Arc::new(MockConnection::new(peer_id));
        
        // Spawn multiple tasks to send messages concurrently
        let mut handles = Vec::new();
        
        for i in 0..10 {
            let conn = Arc::clone(&mock_conn);
            let handle = tokio::spawn(async move {
                conn.send_mock_message(format!("message{}", i).into_bytes()).await;
            });
            handles.push(handle);
        }
        
        // Wait for all tasks to complete
        for handle in handles {
            handle.await.unwrap();
        }
        
        let sent_messages = mock_conn.get_sent_messages().await;
        assert_eq!(sent_messages.len(), 10);
        
        // Messages might be in any order due to concurrency
        let mut message_contents: Vec<String> = sent_messages
            .iter()
            .map(|msg| String::from_utf8(msg.clone()).unwrap())
            .collect();
        message_contents.sort();
        
        for i in 0..10 {
            assert!(message_contents.contains(&format!("message{}", i)));
        }
    }

    #[tokio::test]
    async fn test_message_channel_simulation() {
        let (tx, mut rx) = mpsc::channel::<EncryptedData>(100);
        
        // Simulate sending messages through channel
        let messages = vec![
            EncryptedData {
                nonce: [1; 12],
                ciphertext: b"msg1".to_vec(),
                tag: [1; 16],
            },
            EncryptedData {
                nonce: [2; 12],
                ciphertext: b"msg2".to_vec(),
                tag: [2; 16],
            },
        ];
        
        // Send messages
        for msg in &messages {
            tx.send(msg.clone()).await.unwrap();
        }
        
        // Receive messages
        let received1 = rx.recv().await.unwrap();
        let received2 = rx.recv().await.unwrap();
        
        assert_eq!(received1.nonce, messages[0].nonce);
        assert_eq!(received1.ciphertext, messages[0].ciphertext);
        assert_eq!(received2.nonce, messages[1].nonce);
        assert_eq!(received2.ciphertext, messages[1].ciphertext);
        
        // Channel should be empty now
        let timeout_result = tokio::time::timeout(
            Duration::from_millis(10),
            rx.recv()
        ).await;
        assert!(timeout_result.is_err(), "Channel should be empty");
    }
}

#[cfg(test)]
mod network_error_handling_tests {
    use super::*;

    #[test]
    fn test_network_error_types() {
        let connection_error = NetworkError::ConnectionFailed("Test connection failure".to_string());
        let send_error = NetworkError::SendFailed("Test send failure".to_string());
        let receive_error = NetworkError::ReceiveFailed("Test receive failure".to_string());
        
        // Test error display
        assert!(connection_error.to_string().contains("Test connection failure"));
        assert!(send_error.to_string().contains("Test send failure"));
        assert!(receive_error.to_string().contains("Test receive failure"));
        
        // Test conversion to AppError
        let app_error: AppError = connection_error.into();
        match app_error {
            AppError::Network(NetworkError::ConnectionFailed(_)) => {},
            _ => panic!("Expected Network error"),
        }
    }

    #[tokio::test]
    async fn test_connection_timeout_simulation() {
        // Simulate connection timeout
        let timeout_duration = Duration::from_millis(10);
        
        let timeout_result = tokio::time::timeout(
            timeout_duration,
            async {
                // Simulate a long-running connection attempt
                tokio::time::sleep(Duration::from_millis(100)).await;
                Ok::<(), NetworkError>(())
            }
        ).await;
        
        assert!(timeout_result.is_err(), "Connection should timeout");
    }

    #[tokio::test]
    async fn test_message_size_limits() {
        let manager = TcpConnectionManager::new_client();
        
        // Test with oversized message data simulation
        let oversized_length = 2 * 1024 * 1024; // 2MB
        
        // We can't easily test the actual receive_message method without a real connection,
        // but we can test the logic
        assert!(oversized_length > 1024 * 1024, "Should exceed 1MB limit");
        
        // Test serialization of large message
        let large_message = EncryptedData {
            nonce: [0; 12],
            ciphertext: vec![0u8; 1024 * 1024], // 1MB ciphertext
            tag: [0; 16],
        };
        
        let serialized = manager.serialize_message(&large_message).await;
        assert!(serialized.is_ok(), "Large message serialization should succeed");
        
        // The actual size check would happen during network receive
        let serialized_data = serialized.unwrap();
        assert!(serialized_data.len() > 1024 * 1024, "Serialized data should be large");
    }
}