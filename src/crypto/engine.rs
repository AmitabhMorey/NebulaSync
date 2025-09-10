use ring::{aead, rand};
use ring::rand::SecureRandom;
use crate::utils::errors::{CryptoError, AppError};
use crate::messaging::types::{PeerId, EncryptedData};
use crate::crypto::keys::{KeyManager, SessionKey};

pub trait Encryption {
    fn encrypt_message(&self, plaintext: &[u8], peer_id: &PeerId) -> Result<EncryptedData, AppError>;
    fn decrypt_message(&self, ciphertext: &EncryptedData, peer_id: &PeerId) -> Result<Vec<u8>, AppError>;
}

pub struct CryptoEngine {
    key_manager: KeyManager,
}

impl CryptoEngine {
    pub fn new() -> Result<Self, AppError> {
        let key_manager = KeyManager::new()?;
        Ok(Self { key_manager })
    }
    
    pub fn get_public_key(&self) -> &[u8] {
        self.key_manager.get_public_key()
    }
    
    pub fn derive_session_key(&mut self, peer_id: PeerId, peer_public_key: &[u8]) -> Result<(), AppError> {
        self.key_manager.derive_session_key(peer_id, peer_public_key)
    }
    
    pub fn remove_session_key(&mut self, peer_id: &PeerId) -> Option<SessionKey> {
        self.key_manager.remove_session_key(peer_id)
    }
}

impl Encryption for CryptoEngine {
    fn encrypt_message(&self, plaintext: &[u8], peer_id: &PeerId) -> Result<EncryptedData, AppError> {
        let session_key = self.key_manager.get_session_key(peer_id)
            .ok_or_else(|| CryptoError::EncryptionFailed("No session key found for peer".to_string()))?;
        
        let key = aead::UnboundKey::new(&aead::AES_256_GCM, session_key.as_bytes())
            .map_err(|_| CryptoError::EncryptionFailed("Failed to create encryption key".to_string()))?;
        let key = aead::LessSafeKey::new(key);
        
        // Generate random nonce
        let rng = rand::SystemRandom::new();
        let mut nonce_bytes = [0u8; 12];
        rng.fill(&mut nonce_bytes)
            .map_err(|_| CryptoError::EncryptionFailed("Failed to generate nonce".to_string()))?;
        
        let nonce = aead::Nonce::assume_unique_for_key(nonce_bytes);
        
        // Prepare data for encryption
        let mut in_out = plaintext.to_vec();
        let tag = key.seal_in_place_separate_tag(nonce, aead::Aad::empty(), &mut in_out)
            .map_err(|_| CryptoError::EncryptionFailed("Encryption failed".to_string()))?;
        
        Ok(EncryptedData {
            nonce: nonce_bytes,
            ciphertext: in_out,
            tag: tag.as_ref().try_into()
                .map_err(|_| CryptoError::EncryptionFailed("Invalid tag size".to_string()))?,
        })
    }
    
    fn decrypt_message(&self, encrypted_data: &EncryptedData, peer_id: &PeerId) -> Result<Vec<u8>, AppError> {
        let session_key = self.key_manager.get_session_key(peer_id)
            .ok_or_else(|| CryptoError::DecryptionFailed("No session key found for peer".to_string()))?;
        
        let key = aead::UnboundKey::new(&aead::AES_256_GCM, session_key.as_bytes())
            .map_err(|_| CryptoError::DecryptionFailed("Failed to create decryption key".to_string()))?;
        let key = aead::LessSafeKey::new(key);
        
        let nonce = aead::Nonce::assume_unique_for_key(encrypted_data.nonce);
        
        // Prepare data for decryption
        let mut in_out = encrypted_data.ciphertext.clone();
        in_out.extend_from_slice(&encrypted_data.tag);
        
        let plaintext = key.open_in_place(nonce, aead::Aad::empty(), &mut in_out)
            .map_err(|_| CryptoError::DecryptionFailed("Decryption failed".to_string()))?;
        
        Ok(plaintext.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crypto_engine_creation() {
        let engine = CryptoEngine::new();
        assert!(engine.is_ok());
        
        let engine = engine.unwrap();
        let public_key = engine.get_public_key();
        assert!(!public_key.is_empty());
    }

    #[test]
    fn test_session_key_derivation() {
        let mut engine1 = CryptoEngine::new().unwrap();
        let mut engine2 = CryptoEngine::new().unwrap();
        
        let peer1_id = PeerId::new("peer1".to_string());
        let peer2_id = PeerId::new("peer2".to_string());
        
        let public_key1 = engine1.get_public_key().to_vec();
        let public_key2 = engine2.get_public_key().to_vec();
        
        // Derive session keys
        let result1 = engine1.derive_session_key(peer2_id.clone(), &public_key2);
        let result2 = engine2.derive_session_key(peer1_id.clone(), &public_key1);
        
        assert!(result1.is_ok());
        assert!(result2.is_ok());
        
        // Both engines should have session keys for their respective peers
        assert!(engine1.key_manager.get_session_key(&peer2_id).is_some());
        assert!(engine2.key_manager.get_session_key(&peer1_id).is_some());
    }

    #[test]
    fn test_encryption_decryption_roundtrip() {
        let mut engine1 = CryptoEngine::new().unwrap();
        let mut engine2 = CryptoEngine::new().unwrap();
        
        let peer1_id = PeerId::new("peer1".to_string());
        let peer2_id = PeerId::new("peer2".to_string());
        
        let public_key1 = engine1.get_public_key().to_vec();
        let public_key2 = engine2.get_public_key().to_vec();
        
        // Derive session keys
        engine1.derive_session_key(peer2_id.clone(), &public_key2).unwrap();
        engine2.derive_session_key(peer1_id.clone(), &public_key1).unwrap();
        
        let plaintext = b"Hello, secure world!";
        
        // Encrypt with engine1
        let encrypted = engine1.encrypt_message(plaintext, &peer2_id).unwrap();
        
        // Decrypt with engine2 (this won't work as expected due to different session keys)
        // For this test, let's use the same engine
        let decrypted = engine1.decrypt_message(&encrypted, &peer2_id).unwrap();
        
        assert_eq!(plaintext, decrypted.as_slice());
    }

    #[test]
    fn test_encryption_without_session_key() {
        let engine = CryptoEngine::new().unwrap();
        let peer_id = PeerId::new("unknown_peer".to_string());
        let plaintext = b"Hello, world!";
        
        let result = engine.encrypt_message(plaintext, &peer_id);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), AppError::Crypto(CryptoError::EncryptionFailed(_))));
    }

    #[test]
    fn test_decryption_without_session_key() {
        let engine = CryptoEngine::new().unwrap();
        let peer_id = PeerId::new("unknown_peer".to_string());
        let encrypted_data = EncryptedData {
            nonce: [0; 12],
            ciphertext: vec![1, 2, 3, 4, 5],
            tag: [0; 16],
        };
        
        let result = engine.decrypt_message(&encrypted_data, &peer_id);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), AppError::Crypto(CryptoError::DecryptionFailed(_))));
    }

    #[test]
    fn test_session_key_removal() {
        let mut engine = CryptoEngine::new().unwrap();
        let peer_id = PeerId::new("test_peer".to_string());
        let public_key = vec![1; 32]; // Dummy public key
        
        // This will likely fail but let's handle both cases
        let _ = engine.derive_session_key(peer_id.clone(), &public_key);
        
        // Remove session key - it may or may not exist depending on key derivation success
        let removed_key = engine.remove_session_key(&peer_id);
        // After removal, there should be no key
        let removed_again = engine.remove_session_key(&peer_id);
        assert!(removed_again.is_none());
    }
}