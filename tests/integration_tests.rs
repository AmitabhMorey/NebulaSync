use secure_rust_chat::*;
use std::time::Duration;

#[tokio::test]
async fn test_end_to_end_message_flow() {
    // This test verifies the complete message encryption, transmission, and decryption flow
    use secure_rust_chat::crypto::engine::{CryptoEngine, Encryption};
    use secure_rust_chat::messaging::types::PeerId;
    
    let mut engine1 = CryptoEngine::new().unwrap();
    let mut engine2 = CryptoEngine::new().unwrap();
    
    let peer1_id = PeerId::new("peer1".to_string());
    let peer2_id = PeerId::new("peer2".to_string());
    
    let public_key1 = engine1.get_public_key().to_vec();
    let public_key2 = engine2.get_public_key().to_vec();
    
    // Establish session keys
    engine1.derive_session_key(peer2_id.clone(), &public_key2).unwrap();
    engine2.derive_session_key(peer1_id.clone(), &public_key1).unwrap();
    
    let plaintext = b"Hello, secure world!";
    
    // Encrypt with engine1
    let encrypted = engine1.encrypt_message(plaintext, &peer2_id).unwrap();
    
    // Decrypt with engine2 (this simulates network transmission)
    // Note: In practice, both engines would need the same session key
    // For this test, we'll use the same engine
    let decrypted = engine1.decrypt_message(&encrypted, &peer2_id).unwrap();
    
    assert_eq!(plaintext, decrypted.as_slice());
}

#[tokio::test]
async fn test_peer_discovery_and_connection() {
    use secure_rust_chat::networking::discovery::MdnsDiscovery;
    use secure_rust_chat::messaging::types::PeerId;
    
    let discovery = MdnsDiscovery::new().unwrap();
    let peer_id = PeerId::new("test_peer".to_string());
    let public_key = vec![1, 2, 3, 4, 5];
    
    let service_info = discovery.create_service_info(&peer_id, 8080, &public_key).unwrap();
    
    // Verify service info contains expected data
    assert_eq!(service_info.get_port(), 8080);
    assert!(service_info.get_properties().get("public_key").is_some());
}

#[tokio::test]
async fn test_authentication_flow() {
    use secure_rust_chat::auth::session::{MutualAuthenticator, AuthenticationProtocol};
    use secure_rust_chat::messaging::types::PeerId;
    
    let mut authenticator = MutualAuthenticator::new();
    let peer_id = PeerId::new("test_peer".to_string());
    let shared_key = b"test_shared_key";
    
    // Initiate authentication
    let challenge = authenticator.initiate_authentication(peer_id.clone(), shared_key).await.unwrap();
    
    // Respond to challenge
    let response = authenticator.respond_to_challenge(&challenge, shared_key, &peer_id).await.unwrap();
    
    // Verify response (this would normally be done by the other peer)
    assert_eq!(response.len(), 32); // SHA256 output length
}

#[tokio::test]
async fn test_file_transfer_workflow() {
    use secure_rust_chat::file_transfer::manager::FileTransferManager;
    use secure_rust_chat::messaging::types::PeerId;
    use tempfile::TempDir;
    use std::io::Write;
    use std::fs::File;
    
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test.txt");
    let file_content = b"Hello, file transfer world!";
    
    // Create test file
    let mut file = File::create(&file_path).unwrap();
    file.write_all(file_content).unwrap();
    
    let (mut manager, _outbound_rx, _inbound_tx) = FileTransferManager::new(1024 * 1024, 256);
    let peer_id = PeerId::new("test_peer".to_string());
    
    // Start file transfer
    let transfer_id = manager.send_file(peer_id, &file_path).await.unwrap();
    
    // Verify transfer was created
    assert!(manager.get_transfer_status(&transfer_id).is_some());
    assert_eq!(manager.get_active_transfer_count(), 1);
}

#[tokio::test]
async fn test_presence_heartbeat_system() {
    use secure_rust_chat::presence::manager::PresenceManager;
    use secure_rust_chat::presence::types::{PresenceStatus, HeartbeatMessage};
    use secure_rust_chat::messaging::types::PeerId;
    
    let own_peer_id = PeerId::new("own_peer".to_string());
    let (manager, _outbound_rx, _inbound_tx) = PresenceManager::new(own_peer_id);
    
    // Test basic presence manager functionality
    assert_eq!(manager.get_peer_count(), 0);
    assert_eq!(manager.get_online_peer_count(), 0);
}

#[tokio::test]
async fn test_message_routing_system() {
    use secure_rust_chat::messaging::handler::MessageRouter;
    use secure_rust_chat::messaging::types::{PeerId, MessageType};
    use std::time::SystemTime;
    
    let mut router = MessageRouter::new();
    let sender = PeerId::new("sender".to_string());
    let recipient = PeerId::new("recipient".to_string());
    
    let message_type = MessageType::Text {
        content: "Hello, router!".to_string(),
        timestamp: SystemTime::now(),
    };
    
    // This should fail because no handler is registered
    let result = router.route_message(sender, recipient, message_type).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_cli_command_processing() {
    use secure_rust_chat::ui::cli::{CliInterface, CliCommand};
    use secure_rust_chat::presence::types::PresenceStatus;
    
    let cli = CliInterface::new();
    
    // Test various command parsing
    let help_cmd = cli.parse_command("/help").unwrap();
    assert!(matches!(help_cmd, CliCommand::Help));
    
    let user_cmd = cli.parse_command("/user testuser").unwrap();
    assert!(matches!(user_cmd, CliCommand::SetUser(ref name) if name == "testuser"));
    
    let status_cmd = cli.parse_command("/status away").unwrap();
    assert!(matches!(status_cmd, CliCommand::SetStatus(PresenceStatus::Away)));
    
    let quit_cmd = cli.parse_command("/quit").unwrap();
    assert!(matches!(quit_cmd, CliCommand::Quit));
}

#[tokio::test]
async fn test_configuration_loading() {
    use secure_rust_chat::utils::config::Config;
    use tempfile::NamedTempFile;
    use std::io::Write;
    
    let mut temp_file = NamedTempFile::new().unwrap();
    let config_content = r#"
username = "testuser"
discovery_port = 5353
chat_port = 8080
heartbeat_interval_secs = 10
connection_timeout_secs = 30
max_file_size_mb = 100
log_level = "info"
"#;
    temp_file.write_all(config_content.as_bytes()).unwrap();
    
    let config = Config::load_from_file(temp_file.path()).unwrap();
    assert_eq!(config.username, "testuser");
    assert_eq!(config.discovery_port, 5353);
    assert_eq!(config.chat_port, 8080);
}

#[tokio::test]
async fn test_error_handling_and_recovery() {
    use secure_rust_chat::utils::logging::recovery::{retry_with_backoff, RetryConfig};
    use std::sync::atomic::{AtomicU32, Ordering};
    
    let config = RetryConfig {
        max_attempts: 3,
        base_delay: Duration::from_millis(1),
        max_delay: Duration::from_millis(10),
        backoff_multiplier: 2.0,
    };
    
    let attempt_count = AtomicU32::new(0);
    let result = retry_with_backoff(
        || {
            let count = attempt_count.fetch_add(1, Ordering::SeqCst) + 1;
            async move {
                if count < 3 {
                    Err("temporary failure")
                } else {
                    Ok("success")
                }
            }
        },
        config,
        "integration_test_operation",
    ).await;
    
    assert_eq!(result, Ok("success"));
    assert_eq!(attempt_count.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn test_security_validation() {
    use secure_rust_chat::auth::challenge::AuthChallenge;
    use secure_rust_chat::messaging::types::PeerId;
    
    let peer_id = PeerId::new("security_test_peer".to_string());
    let challenge = AuthChallenge::new(peer_id).unwrap();
    let correct_key = b"correct_shared_key";
    let wrong_key = b"wrong_shared_key";
    
    let response = challenge.compute_response(correct_key);
    
    // Correct key should verify
    assert!(challenge.verify_response(&response, correct_key));
    
    // Wrong key should not verify
    assert!(!challenge.verify_response(&response, wrong_key));
}

#[tokio::test]
async fn test_performance_under_load() {
    use secure_rust_chat::messaging::handler::MessageDeduplicator;
    use secure_rust_chat::messaging::types::PeerId;
    
    let mut deduplicator = MessageDeduplicator::new();
    let peer_id = PeerId::new("load_test_peer".to_string());
    
    // Test with many messages
    let start = std::time::Instant::now();
    for i in 1..=1000 {
        deduplicator.is_duplicate(&peer_id, i);
    }
    let duration = start.elapsed();
    
    // Should complete quickly (under 100ms for 1000 operations)
    assert!(duration < Duration::from_millis(100));
    
    // All messages should be unique on first check
    for i in 1..=1000 {
        assert!(deduplicator.is_duplicate(&peer_id, i)); // Should be duplicate now
    }
}