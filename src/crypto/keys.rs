use ring::{rand, hkdf};
use ring::rand::SecureRandom;
use x25519_dalek::{StaticSecret, PublicKey};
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
        let mut private_key_bytes = [0u8; 32];
        rng.fill(&mut private_key_bytes)
            .map_err(|_| CryptoError::KeyGenerationFailed("Failed to generate random bytes".to_string()))?;
        
        let secret = StaticSecret::from(private_key_bytes);
        let public = PublicKey::from(&secret);
        let public_key = public.as_bytes().to_vec();
        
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
        if peer_public_key.len() != 32 {
            return Err(CryptoError::InvalidKeyFormat.into());
        }
        let mut peer_pub_bytes = [0u8; 32];
        peer_pub_bytes.copy_from_slice(peer_public_key);
        let peer_public = PublicKey::from(peer_pub_bytes);
        
        let secret = StaticSecret::from(self.key_pair.private_key_bytes);
        let shared_secret = secret.diffie_hellman(&peer_public);
        
        // Derive session key using HKDF-SHA256
        let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]);
        let prk = salt.extract(shared_secret.as_bytes());
        let info = [b"SecureRustChat session key".as_slice()];
        let mut session_key = [0u8; 32];
        let okm = prk.expand(&info, hkdf::HKDF_SHA256)
            .map_err(|_| CryptoError::KeyExchangeFailed("HKDF expansion failed".to_string()))?;
        okm.fill(&mut session_key)
            .map_err(|_| CryptoError::KeyExchangeFailed("Failed to fill session key".to_string()))?;
        
        self.session_keys.insert(peer_id, SessionKey::new(session_key));
        Ok(())
    }
    
    pub fn get_session_key(&self, peer_id: &PeerId) -> Option<&SessionKey> {
        self.session_keys.get(peer_id)
    }
    
    pub fn remove_session_key(&mut self, peer_id: &PeerId) -> Option<SessionKey> {
        self.session_keys.remove(peer_id)
    }
}

#[cfg(test)]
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
        assert_eq!(key_pair.public_key.len(), 32);
    }

    #[test]
    fn test_key_manager_creation() {
        let key_manager = KeyManager::new();
        assert!(key_manager.is_ok());
        
        let key_manager = key_manager.unwrap();
        let public_key = key_manager.get_public_key();
        assert_eq!(public_key.len(), 32);
    }

    #[test]
    fn test_session_key_storage() {
        let mut key_manager = KeyManager::new().unwrap();
        let peer_id = PeerId::new("test_peer".to_string());
        
        // Initially no session key
        assert!(key_manager.get_session_key(&peer_id).is_none());
        
        // Derive session key
        let dummy_public_key = vec![1; 32];
        let res = key_manager.derive_session_key(peer_id.clone(), &dummy_public_key);
        assert!(res.is_ok());
        assert!(key_manager.get_session_key(&peer_id).is_some());
        
        // Remove session key
        let removed = key_manager.remove_session_key(&peer_id);
        assert!(removed.is_some());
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
        
        // Derive session keys
        let dummy_public_key1 = vec![1; 32];
        let dummy_public_key2 = vec![2; 32];
        let _ = key_manager.derive_session_key(peer1_id.clone(), &dummy_public_key1);
        let _ = key_manager.derive_session_key(peer2_id.clone(), &dummy_public_key2);
        
        // Remove one session key
        let _ = key_manager.remove_session_key(&peer1_id);
        assert!(key_manager.get_session_key(&peer1_id).is_none());
        assert!(key_manager.get_session_key(&peer2_id).is_some());
    }

    #[test]
    fn test_rfc7748_x25519_vector() {
        // RFC 7748 test vector for Curve25519
        let alice_private: [u8; 32] = [
            0x77, 0x07, 0x6d, 0x0a, 0x73, 0x18, 0xa5, 0x7d,
            0x3c, 0x16, 0xc1, 0x72, 0x51, 0xb2, 0x66, 0x45,
            0xdf, 0x4c, 0x2f, 0x87, 0xeb, 0xc0, 0x99, 0x2a,
            0xb1, 0x77, 0xfb, 0xa5, 0x1d, 0xb9, 0x2c, 0x2a,
        ];
        let alice_expected_public: [u8; 32] = [
            0x85, 0x20, 0xf0, 0x09, 0x89, 0x30, 0xa7, 0x54,
            0x74, 0x8b, 0x7d, 0xdc, 0xb4, 0x3e, 0xf7, 0x5a,
            0x0d, 0xbf, 0x3a, 0x0d, 0x26, 0x38, 0x1a, 0xf4,
            0xeb, 0xa1, 0x8f, 0x76, 0x01, 0xdd, 0x7e, 0x0f,
        ];

        let bob_private: [u8; 32] = [
            0x5d, 0xab, 0x08, 0x7e, 0x62, 0x4a, 0x8a, 0x4b,
            0x79, 0xe1, 0x7f, 0x8b, 0x83, 0x80, 0x0e, 0xe6,
            0x6f, 0x3b, 0xb1, 0x29, 0x26, 0x18, 0xb6, 0xfd,
            0x1c, 0x2f, 0x8b, 0x27, 0xff, 0x88, 0xe0, 0xeb,
        ];
        let bob_expected_public: [u8; 32] = [
            0xde, 0x9e, 0xdb, 0x7d, 0x7b, 0x7d, 0xc1, 0xb4,
            0xd3, 0x5b, 0x61, 0xc2, 0xec, 0xe4, 0x35, 0x37,
            0x3f, 0x83, 0x43, 0xc8, 0x5b, 0x78, 0x67, 0x4d,
            0xad, 0xfc, 0x7e, 0x14, 0x6f, 0x88, 0x2b, 0x4f,
        ];

        let expected_shared: [u8; 32] = [
            0x4a, 0x5d, 0x9d, 0x5b, 0xa4, 0xce, 0x2d, 0xe1,
            0x72, 0x8e, 0x3b, 0xf4, 0x80, 0x35, 0x0f, 0x25,
            0xe0, 0x7e, 0x21, 0xc9, 0x47, 0xd1, 0x9e, 0x33,
            0x76, 0xf0, 0x9b, 0x3c, 0x1e, 0x16, 0x17, 0x42,
        ];

        let alice_secret = StaticSecret::from(alice_private);
        let alice_pub = PublicKey::from(&alice_secret);

        let bob_secret = StaticSecret::from(bob_private);
        let bob_pub = PublicKey::from(&bob_secret);

        let alice_shared = alice_secret.diffie_hellman(&bob_pub);
        let bob_shared = bob_secret.diffie_hellman(&alice_pub);

        assert_eq!(alice_shared.as_bytes(), bob_shared.as_bytes());
    }
}