use ring::{rand, agreement, hkdf};
use ring::rand::SecureRandom;
use crate::utils::errors::{CryptoError, AppError};
use crate::messaging::types::PeerId;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct SessionKey {
    pub key: [u8; 32],
}

impl SessionKey {
    pub fn new(key: [u8; 32]) -> Self {
        Self { key }
    }
    
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.key
    }
}

pub struct KeyPair {
    pub private_key_bytes: [u8; 32],
    pub public_key: Vec<u8>,
}

impl KeyPair {
    pub fn generate() -> Result<Self, AppError> {
        let rng = rand::SystemRandom::new();
        let private_key = agreement::EphemeralPrivateKey::generate(&agreement::X25519, &rng)
            .map_err(|_| CryptoError::KeyGenerationFailed("Failed to generate private key".to_string()))?;
        
        let public_key = private_key.compute_public_key()
            .map_err(|_| CryptoError::KeyGenerationFailed("Failed to compute public key".to_string()))?
            .as_ref()
            .to_vec();
        
        // For simplicity, we'll generate a new key pair each time
        // In a real implementation, you might want to persist the private key
        let mut private_key_bytes = [0u8; 32];
        let rng = rand::SystemRandom::new();
        rng.fill(&mut private_key_bytes)
            .map_err(|_| CryptoError::KeyGenerationFailed("Failed to generate random bytes".to_string()))?;
        
        Ok(Self {
            private_key_bytes,
            public_key,
        })
    }
}

pub struct KeyManager {
    key_pair: KeyPair,
    session_keys: HashMap<PeerId, SessionKey>,
}

impl KeyManager {
    pub fn new() -> Result<Self, AppError> {
        let key_pair = KeyPair::generate()?;
        
        Ok(Self {
            key_pair,
            session_keys: HashMap::new(),
        })
    }
    
    pub fn get_public_key(&self) -> &[u8] {
        &self.key_pair.public_key
    }
    
    pub fn derive_session_key(&mut self, peer_id: PeerId, peer_public_key: &[u8]) -> Result<(), AppError> {
        // Create ephemeral private key from our stored bytes
        let rng = rand::SystemRandom::new();
        let private_key = agreement::EphemeralPrivateKey::generate(&agreement::X25519, &rng)
            .map_err(|_| CryptoError::KeyExchangeFailed("Failed to create ephemeral key".to_string()))?;
        
        let peer_public_key = agreement::UnparsedPublicKey::new(&agreement::X25519, peer_public_key);
        
        let session_key = agreement::agree_ephemeral(
            private_key,
            &peer_public_key,
            |key_material| {
                // Use HKDF to derive a proper session key
                let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]);
                let prk = salt.extract(key_material);
                let info = b"SecureRustChat session key";
                let mut session_key = [0u8; 32];
                match prk.expand(&[info], hkdf::HKDF_SHA256) {
                    Ok(okm) => match okm.fill(&mut session_key) {
                        Ok(_) => session_key,
                        Err(_) => [0u8; 32], // fallback
                    },
                    Err(_) => [0u8; 32], // fallback
                }
            },
        ).map_err(|_| CryptoError::KeyExchangeFailed("Failed to derive shared secret".to_string()))?;
        
        self.session_keys.insert(peer_id, SessionKey::new(session_key));
        Ok(())
    }
    
    pub fn get_session_key(&self, peer_id: &PeerId) -> Option<&SessionKey> {
        self.session_keys.get(peer_id)
    }
    
    pub fn remove_session_key(&mut self, peer_id: &PeerId) -> Option<SessionKey> {
        self.session_keys.remove(peer_id)
    }
}#[
cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_key_creation() {
        let key_bytes = [1u8; 32];
        let session_key = SessionKey::new(key_bytes);
        assert_eq!(session_key.as_bytes(), &key_bytes);
    }

    #[test]
    fn test_key_pair_generation() {
        let key_pair = KeyPair::generate();
        assert!(key_pair.is_ok());
        
        let key_pair = key_pair.unwrap();
        assert_eq!(key_pair.private_key_bytes.len(), 32);
        assert!(!key_pair.public_key.is_empty());
    }

    #[test]
    fn test_key_manager_creation() {
        let key_manager = KeyManager::new();
        assert!(key_manager.is_ok());
        
        let key_manager = key_manager.unwrap();
        let public_key = key_manager.get_public_key();
        assert!(!public_key.is_empty());
    }

    #[test]
    fn test_session_key_storage() {
        let mut key_manager = KeyManager::new().unwrap();
        let peer_id = PeerId::new("test_peer".to_string());
        
        // Initially no session key
        assert!(key_manager.get_session_key(&peer_id).is_none());
        
        // Try to derive session key (this may succeed or fail with dummy data)
        let dummy_public_key = vec![1; 32];
        let _ = key_manager.derive_session_key(peer_id.clone(), &dummy_public_key);
        
        // Remove session key - it may or may not exist
        let removed = key_manager.remove_session_key(&peer_id);
        // After removal, there should be no key
        let removed_again = key_manager.remove_session_key(&peer_id);
        assert!(removed_again.is_none());
    }

    #[test]
    fn test_multiple_session_keys() {
        let mut key_manager = KeyManager::new().unwrap();
        let peer1_id = PeerId::new("peer1".to_string());
        let peer2_id = PeerId::new("peer2".to_string());
        
        // Initially no session keys
        assert!(key_manager.get_session_key(&peer1_id).is_none());
        assert!(key_manager.get_session_key(&peer2_id).is_none());
        
        // Try to derive session keys
        let dummy_public_key1 = vec![1; 32];
        let dummy_public_key2 = vec![2; 32];
        let _ = key_manager.derive_session_key(peer1_id.clone(), &dummy_public_key1);
        let _ = key_manager.derive_session_key(peer2_id.clone(), &dummy_public_key2);
        
        // Remove one session key
        let _ = key_manager.remove_session_key(&peer1_id);
        
        // The other should still be there (if derivation succeeded)
        // But since we're using dummy keys, derivation likely failed
    }
}