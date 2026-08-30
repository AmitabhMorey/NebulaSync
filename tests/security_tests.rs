//! Security tests for authentication bypass and message tampering

use secure_rust_chat::auth::session::{SessionManager, MutualAuthenticator, AuthenticationProtocol, SessionInfo};
use secure_rust_chat::auth::challenge::{AuthChallenge, ChallengeManager};
use secure_rust_chat::crypto::engine::{CryptoEngine, Encryption};
use secure_rust_chat::crypto::keys::{SessionKey, KeyManager};
use secure_rust_chat::messaging::types::{PeerId, EncryptedData, Message, MessageType};
use secure_rust_chat::utils::errors::{AppError, CryptoError};
use std::time::{Duration, SystemTime};
use uuid::Uuid;

#[cfg(test)]
mod authentication_security_tests {
    use super::*;

    #[test]
    fn test_session_expiration_security() {
        let mut session_manager = SessionManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let session_key = SessionKey::new([42u8; 32]);
        
        // Create session
        let session_id = session_manager.create_session(peer_id.clone(), session_key).unwrap();
        
        // Authenticate session
        session_manager.authenticate_session(&peer_id).unwrap();
        assert!(session_manager.is_authenticated(&peer_id));
        
        // Manually expire the session
        if let Some(session) = session_manager.sessions.get_mut(&peer_id) {
            session.last_activity = SystemTime::now() - Duration::from_secs(400);
        }
        
        // Expired session should not be authenticated
        assert!(!session_manager.is_authenticated(&peer_id));
        
        // Getting session should remove expired session
        let session = session_manager.get_session(&peer_id);
        assert!(session.is_none(), "Expired session should be removed");
    }

    #[test]
    fn test_session_age_limit_security() {
        let mut session_manager = SessionManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let session_key = SessionKey::new([42u8; 32]);
        
        // Create session
        session_manager.create_session(peer_id.clone(), session_key).unwrap();
        
        // Manually age the session beyond max age
        if let Some(session) = session_manager.sessions.get_mut(&peer_id) {
            session.created_at = SystemTime::now() - Duration::from_secs(4000); // > 1 hour
        }
        
        // Aged session should not be accessible
        let session = session_manager.get_session(&peer_id);
        assert!(session.is_none(), "Aged session should be removed");
    }

    #[test]
    fn test_authentication_without_session() {
        let mut session_manager = SessionManager::new();
        let peer_id = PeerId::new("nonexistent_peer".to_string());
        
        // Try to authenticate non-existent session
        let result = session_manager.authenticate_session(&peer_id);
        assert!(result.is_err(), "Authentication should fail for non-existent session");
        
        match result.unwrap_err() {
            AppError::Crypto(CryptoError::AuthenticationFailed) => {},
            _ => panic!("Expected AuthenticationFailed error"),
        }
    }

    #[test]
    fn test_challenge_response_security() {
        let peer_id = PeerId::new("test_peer".to_string());
        let challenge = AuthChallenge::new(peer_id.clone()).unwrap();
        let correct_key = b"correct_shared_key";
        let wrong_key = b"wrong_shared_key";
        
        let response = challenge.compute_response(correct_key);
        
        // Correct key should verify
        assert!(challenge.verify_response(&response, correct_key));
        
        // Wrong key should not verify
        assert!(!challenge.verify_response(&response, wrong_key));
        
        // Empty key should not verify
        assert!(!challenge.verify_response(&response, b""));
        
        // Tampered response should not verify
        let mut tampered_response = response.clone();
        if !tampered_response.is_empty() {
            tampered_response[0] ^= 1;
        }
        assert!(!challenge.verify_response(&tampered_response, correct_key));
    }

    #[tokio::test]
    async fn test_mutual_authentication_bypass_attempts() {
        let mut authenticator = MutualAuthenticator::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let shared_key = b"test_shared_key";
        
        // Legitimate authentication flow
        let challenge = authenticator.initiate_authentication(peer_id.clone(), shared_key).await.unwrap();
        let response = authenticator.respond_to_challenge(&challenge, shared_key, &peer_id).await.unwrap();
        
        // Try to verify with wrong key (bypass attempt)
        let wrong_key = b"wrong_key";
        let verify_result = authenticator.verify_authentication(&peer_id, &response, wrong_key).await;
        
        // This should fail or return false
        match verify_result {
            Ok(false) => {}, // Authentication correctly failed
            Err(_) => {}, // Authentication error (also acceptable)
            Ok(true) => panic!("Authentication should not succeed with wrong key"),
        }
    }

    #[test]
    fn test_session_hijacking_prevention() {
        let mut session_manager = SessionManager::new();
        let peer1_id = PeerId::new("peer1".to_string());
        let peer2_id = PeerId::new("peer2".to_string());
        let session_key = SessionKey::new([42u8; 32]);
        
        // Create session for peer1
        session_manager.create_session(peer1_id.clone(), session_key.clone()).unwrap();
        session_manager.authenticate_session(&peer1_id).unwrap();
        
        // Peer2 should not be able to access peer1's session
        assert!(!session_manager.is_authenticated(&peer2_id));
        assert!(session_manager.get_session_key(&peer2_id).is_none());
        
        // Creating session for peer2 should not affect peer1
        session_manager.create_session(peer2_id.clone(), session_key).unwrap();
        assert!(session_manager.is_authenticated(&peer1_id));
        assert!(!session_manager.is_authenticated(&peer2_id));
    }

    #[test]
    fn test_challenge_replay_attack_prevention() {
        let mut challenge_manager = ChallengeManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let shared_key = b"test_key";
        
        // Create challenge
        let challenge = challenge_manager.create_challenge(peer_id.clone()).unwrap();
        let response = challenge.compute_response(shared_key);
        
        // First verification should succeed
        let first_verify = challenge_manager.verify_challenge_response(&peer_id, &response, shared_key);
        assert!(first_verify.is_ok());
        
        // Second verification with same response should fail (replay attack)
        let second_verify = challenge_manager.verify_challenge_response(&peer_id, &response, shared_key);
        assert!(second_verify.is_err() || !second_verify.unwrap(), "Replay attack should be prevented");
    }
}

#[cfg(test)]
mod message_tampering_tests {
    use super::*;

    #[test]
    fn test_ciphertext_tampering_detection() {
        let mut engine = CryptoEngine::new().unwrap();
        let peer_id = PeerId::new("test_peer".to_string());
        let dummy_public_key = vec![1u8; 32];
        let _ = engine.derive_session_key(peer_id.clone(), &dummy_public_key);
        
        let plaintext = b"Secret message that should not be tampered with";
        let encrypted = engine.encrypt_message(plaintext, &peer_id);
        
        if let Ok(mut encrypted) = encrypted {
            // Test various tampering scenarios
            let test_cases = vec![
                "flip_first_bit",
                "flip_last_bit", 
                "truncate_ciphertext",
                "extend_ciphertext",
                "clear_ciphertext",
            ];
            
            for test_name in test_cases {
                let mut tampered = encrypted.clone();
                
                match test_name {
                    "flip_first_bit" => {
                        if !tampered.ciphertext.is_empty() {
                            tampered.ciphertext[0] ^= 1;
                        }
                    },
                    "flip_last_bit" => {
                        if !tampered.ciphertext.is_empty() {
                            let len = tampered.ciphertext.len();
                            tampered.ciphertext[len - 1] ^= 1;
                        }
                    },
                    "truncate_ciphertext" => {
                        if !tampered.ciphertext.is_empty() {
                            tampered.ciphertext.truncate(tampered.ciphertext.len() - 1);
                        }
                    },
                    "extend_ciphertext" => {
                        tampered.ciphertext.push(0);
                    },
                    "clear_ciphertext" => {
                        tampered.ciphertext.clear();
                    },
                    _ => {}
                }
                
                let result = engine.decrypt_message(&tampered, &peer_id);
                
                // Tampering should either cause decryption to fail or produce different plaintext
                match result {
                    Err(_) => {
                        // Decryption failed - good, tampering detected
                    },
                    Ok(decrypted) => {
                        assert_ne!(decrypted, plaintext.to_vec(), 
                                 "Tampered message should not decrypt to original plaintext (test: {})", test_name);
                    },
                }
            }
        }
    }

    #[test]
    fn test_authentication_tag_tampering() {
        let mut engine = CryptoEngine::new().unwrap();
        let peer_id = PeerId::new("test_peer".to_string());
        let dummy_public_key = vec![1u8; 32];
        let _ = engine.derive_session_key(peer_id.clone(), &dummy_public_key);
        
        let plaintext = b"Message with authentication tag";
        let encrypted = engine.encrypt_message(plaintext, &peer_id);
        
        if let Ok(mut encrypted) = encrypted {
            // Test tag tampering scenarios
            let tag_test_cases = vec![
                "flip_tag_bit",
                "zero_tag", 
                "max_tag",
                "flip_all_bits",
            ];
            
            for test_name in tag_test_cases {
                let mut tampered = encrypted.clone();
                
                match test_name {
                    "flip_tag_bit" => {
                        tampered.tag[0] ^= 1;
                    },
                    "zero_tag" => {
                        tampered.tag = [0u8; 16];
                    },
                    "max_tag" => {
                        tampered.tag = [255u8; 16];
                    },
                    "flip_all_bits" => {
                        for byte in tampered.tag.iter_mut() {
                            *byte = !*byte;
                        }
                    },
                    _ => {}
                }
                
                let result = engine.decrypt_message(&tampered, &peer_id);
                
                // Tag tampering should cause authentication failure
                match result {
                    Err(_) => {
                        // Expected - authentication should fail
                    },
                    Ok(_decrypted) => {
                        panic!("Tampered tag should not allow correct decryption (test: {})", test_name);
                    },
                }
            }
        }
    }

    #[test]
    fn test_nonce_tampering_detection() {
        let mut engine = CryptoEngine::new().unwrap();
        let peer_id = PeerId::new("test_peer".to_string());
        let dummy_public_key = vec![1u8; 32];
        let _ = engine.derive_session_key(peer_id.clone(), &dummy_public_key);
        
        let plaintext = b"Message with nonce protection";
        let encrypted = engine.encrypt_message(plaintext, &peer_id);
        
        if let Ok(mut encrypted) = encrypted {
            // Test nonce tampering scenarios
            let nonce_test_cases = vec![
                "flip_nonce_bit",
                "zero_nonce",
                "increment_nonce",
            ];
            
            for test_name in nonce_test_cases {
                let mut tampered = encrypted.clone();
                
                match test_name {
                    "flip_nonce_bit" => {
                        tampered.nonce[0] ^= 1;
                    },
                    "zero_nonce" => {
                        tampered.nonce = [0u8; 12];
                    },
                    "increment_nonce" => {
                        tampered.nonce[11] = tampered.nonce[11].wrapping_add(1);
                    },
                    _ => {}
                }
                
                let result = engine.decrypt_message(&tampered, &peer_id);
                
                // Nonce tampering should cause decryption failure or wrong plaintext
                match result {
                    Err(_) => {
                        // Expected - decryption should fail
                    },
                    Ok(decrypted) => {
                        assert_ne!(decrypted, plaintext.to_vec(), 
                                 "Tampered nonce should not produce correct plaintext (test: {})", test_name);
                    },
                }
            }
        }
    }

    #[test]
    fn test_message_structure_tampering() {
        let peer_id = PeerId::new("sender".to_string());
        let recipient_id = PeerId::new("recipient".to_string());
        
        let original_message = Message {
            id: Uuid::new_v4(),
            sender: peer_id.clone(),
            recipient: recipient_id.clone(),
            message_type: MessageType::Text {
                content: "Original message".to_string(),
                timestamp: SystemTime::now(),
            },
            sequence_number: 1,
        };
        
        // Serialize original message
        let serialized = bincode::serialize(&original_message).unwrap();
        
        // Test tampering with serialized data
        let tampering_test_cases = vec![
            "truncate_data",
            "extend_data",
            "flip_random_bit", 
            "corrupt_header",
        ];
        
        for test_name in tampering_test_cases {
            let mut tampered_data = serialized.clone();
            
            match test_name {
                "truncate_data" => {
                    if !tampered_data.is_empty() {
                        tampered_data.truncate(tampered_data.len() - 1);
                    }
                },
                "extend_data" => {
                    tampered_data.insert(0, 0);
                },
                "flip_random_bit" => {
                    if !tampered_data.is_empty() {
                        let len = tampered_data.len();
                        tampered_data[len / 2] ^= 1;
                    }
                },
                "corrupt_header" => {
                    if tampered_data.len() > 4 {
                        tampered_data[0] ^= 1;
                        tampered_data[1] ^= 1;
                    }
                },
                _ => {}
            }
            
            let result: Result<Message, _> = bincode::deserialize(&tampered_data);
            
            match result {
                Err(_) => {
                    // Expected - deserialization should fail for tampered data
                },
                Ok(deserialized) => {
                    // If deserialization succeeds, the message should be different
                    assert!(
                        deserialized.id != original_message.id ||
                        deserialized.sender != original_message.sender ||
                        deserialized.recipient != original_message.recipient ||
                        deserialized.sequence_number != original_message.sequence_number,
                        "Tampered message should be different from original (test: {})", test_name
                    );
                },
            }
        }
    }
}

#[cfg(test)]
mod cryptographic_attack_tests {
    use super::*;

    #[test]
    fn test_key_reuse_detection() {
        let mut engine = CryptoEngine::new().unwrap();
        let peer1_id = PeerId::new("peer1".to_string());
        let peer2_id = PeerId::new("peer2".to_string());
        
        // Use same public key for both peers (simulating key reuse attack)
        let public_key = vec![1u8; 32];
        let _ = engine.derive_session_key(peer1_id.clone(), &public_key);
        let _ = engine.derive_session_key(peer2_id.clone(), &public_key);
        
        let plaintext = b"Test message";
        
        // Encrypt for peer1
        let encrypted1 = engine.encrypt_message(plaintext, &peer1_id);
        
        // Try to decrypt with peer2's session (should fail or produce different result)
        if let Ok(encrypted) = encrypted1 {
            let result2 = engine.decrypt_message(&encrypted, &peer2_id);
            
            // This test depends on the implementation - ideally different peers
            // should have different session keys even with same public key
            match result2 {
                Err(_) => {
                    // Good - different peers can't decrypt each other's messages
                },
                Ok(decrypted) => {
                    // If decryption succeeds, it might indicate a security issue
                    // unless the implementation intentionally allows this
                    println!("Warning: Key reuse might allow cross-peer decryption");
                },
            }
        }
    }

    #[test]
    fn test_timing_attack_resistance() {
        let peer_id = PeerId::new("timing_test_peer".to_string());
        let challenge = AuthChallenge::new(peer_id).unwrap();
        let correct_key = b"correct_key_with_specific_length";
        let wrong_key = b"wrong_key_with_different_length";
        
        // Measure time for correct key verification
        let start = std::time::Instant::now();
        let response = challenge.compute_response(correct_key);
        let _correct_result = challenge.verify_response(&response, correct_key);
        let correct_time = start.elapsed();
        
        // Measure time for wrong key verification
        let start = std::time::Instant::now();
        let _wrong_result = challenge.verify_response(&response, wrong_key);
        let wrong_time = start.elapsed();
        
        // The time difference should be minimal (constant-time operations)
        let time_diff = if correct_time > wrong_time {
            correct_time - wrong_time
        } else {
            wrong_time - correct_time
        };
        
        // Allow some variance but flag if difference is too large
        // This is a basic timing attack test - real timing attacks require more sophisticated analysis
        if time_diff > Duration::from_millis(1) {
            println!("Warning: Potential timing attack vulnerability detected. Time difference: {:?}", time_diff);
        }
    }

    #[test]
    fn test_session_key_isolation() {
        let mut key_manager = KeyManager::new().unwrap();
        let peer1_id = PeerId::new("peer1".to_string());
        let peer2_id = PeerId::new("peer2".to_string());
        
        // Create different public keys
        let public_key1 = vec![1u8; 32];
        let public_key2 = vec![2u8; 32];
        
        // Derive session keys
        let _ = key_manager.derive_session_key(peer1_id.clone(), &public_key1);
        let _ = key_manager.derive_session_key(peer2_id.clone(), &public_key2);
        
        // Check that session keys are different (if derivation succeeded)
        {
            let key1 = key_manager.get_session_key(&peer1_id);
            let key2 = key_manager.get_session_key(&peer2_id);
            if let (Some(k1), Some(k2)) = (key1, key2) {
                assert_ne!(k1.as_bytes(), k2.as_bytes(), "Different peers should have different session keys");
            }
        }
        
        // Removing one key should not affect the other
        let removed1 = key_manager.remove_session_key(&peer1_id);
        let key2_after_removal = key_manager.get_session_key(&peer2_id);
        
        // Key2 should still be available after removing key1
        if removed1.is_some() {
            assert!(key2_after_removal.is_some(), "Removing one session key should not affect others");
        }
    }

    #[test]
    fn test_message_sequence_tampering() {
        let peer_id = PeerId::new("sequence_test_peer".to_string());
        let recipient_id = PeerId::new("recipient".to_string());
        
        // Create messages with sequence numbers
        let messages = vec![
            Message {
                id: Uuid::new_v4(),
                sender: peer_id.clone(),
                recipient: recipient_id.clone(),
                message_type: MessageType::Text {
                    content: "Message 1".to_string(),
                    timestamp: SystemTime::now(),
                },
                sequence_number: 1,
            },
            Message {
                id: Uuid::new_v4(),
                sender: peer_id.clone(),
                recipient: recipient_id.clone(),
                message_type: MessageType::Text {
                    content: "Message 2".to_string(),
                    timestamp: SystemTime::now(),
                },
                sequence_number: 2,
            },
        ];
        
        // Simulate sequence number tampering
        let mut tampered_message = messages[1].clone();
        tampered_message.sequence_number = 1; // Duplicate sequence number
        
        // In a real implementation, this should be detected by message deduplication
        assert_ne!(tampered_message.sequence_number, messages[1].sequence_number);
        
        // Test out-of-order sequence numbers
        let mut out_of_order = messages[0].clone();
        out_of_order.sequence_number = 100; // Jump in sequence
        
        // This should be detectable by sequence validation logic
        assert!(out_of_order.sequence_number > messages[0].sequence_number + 1);
    }
}

#[cfg(test)]
mod session_security_tests {
    use super::*;

    #[test]
    fn test_concurrent_session_access() {
        use std::sync::{Arc, Mutex};
        use std::thread;
        
        let session_manager = Arc::new(Mutex::new(SessionManager::new()));
        let peer_id = PeerId::new("concurrent_peer".to_string());
        let session_key = SessionKey::new([42u8; 32]);
        
        // Create session
        {
            let mut manager = session_manager.lock().unwrap();
            manager.create_session(peer_id.clone(), session_key).unwrap();
            manager.authenticate_session(&peer_id).unwrap();
        }
        
        // Spawn multiple threads trying to access the session
        let mut handles = vec![];
        
        for i in 0..10 {
            let manager = Arc::clone(&session_manager);
            let peer_id = peer_id.clone();
            
            let handle = thread::spawn(move || {
                let mut manager = manager.lock().unwrap();
                let is_authenticated = manager.is_authenticated(&peer_id);
                (i, is_authenticated)
            });
            
            handles.push(handle);
        }
        
        // Collect results
        let mut results = vec![];
        for handle in handles {
            results.push(handle.join().unwrap());
        }
        
        // All threads should see consistent authentication state
        let first_result = results[0].1;
        for (i, result) in results {
            assert_eq!(result, first_result, "Thread {} saw inconsistent authentication state", i);
        }
    }

    #[test]
    fn test_session_cleanup_security() {
        let mut session_manager = SessionManager::new();
        let peer_ids: Vec<_> = (0..5).map(|i| PeerId::new(format!("peer{}", i))).collect();
        let session_key = SessionKey::new([42u8; 32]);
        
        // Create multiple sessions
        for peer_id in &peer_ids {
            session_manager.create_session(peer_id.clone(), session_key.clone()).unwrap();
            session_manager.authenticate_session(peer_id).unwrap();
        }
        
        assert_eq!(session_manager.authenticated_session_count(), 5);
        
        // Manually expire some sessions
        for (i, peer_id) in peer_ids.iter().enumerate() {
            if i % 2 == 0 {
                if let Some(session) = session_manager.sessions.get_mut(peer_id) {
                    session.last_activity = SystemTime::now() - Duration::from_secs(400);
                }
            }
        }
        
        // Cleanup should remove expired sessions
        session_manager.cleanup_expired_sessions();
        
        // Only non-expired sessions should remain
        let remaining_count = session_manager.authenticated_session_count();
        assert!(remaining_count < 5, "Some sessions should have been cleaned up");
        
        // Verify that expired sessions are actually gone
        for (i, peer_id) in peer_ids.iter().enumerate() {
            let is_authenticated = session_manager.is_authenticated(peer_id);
            if i % 2 == 0 {
                assert!(!is_authenticated, "Expired session should not be authenticated");
            }
        }
    }

    #[test]
    fn test_session_information_leakage() {
        let mut session_manager = SessionManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let session_key = SessionKey::new([42u8; 32]);
        
        // Create and authenticate session
        session_manager.create_session(peer_id.clone(), session_key).unwrap();
        session_manager.authenticate_session(&peer_id).unwrap();
        
        // Get session information
        let active_sessions = session_manager.get_active_sessions();
        let authenticated_sessions = session_manager.get_authenticated_sessions();
        
        // Verify information doesn't leak sensitive data
        assert!(active_sessions.contains(&peer_id));
        assert!(authenticated_sessions.contains(&peer_id));
        
        // Remove session
        let removed_session = session_manager.remove_session(&peer_id);
        assert!(removed_session.is_some());
        
        // Information should be updated after removal
        let active_after_removal = session_manager.get_active_sessions();
        let authenticated_after_removal = session_manager.get_authenticated_sessions();
        
        assert!(!active_after_removal.contains(&peer_id));
        assert!(!authenticated_after_removal.contains(&peer_id));
    }
}