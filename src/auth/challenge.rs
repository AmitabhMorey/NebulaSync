use ring::{rand, digest};
use ring::rand::SecureRandom;
use crate::messaging::types::PeerId;
use crate::utils::errors::{AppError, CryptoError};
use std::collections::HashMap;
use std::time::{SystemTime, Duration};

#[derive(Debug, Clone)]
pub struct AuthChallenge {
    pub challenge: Vec<u8>,
    pub timestamp: SystemTime,
    pub peer_id: PeerId,
}

impl AuthChallenge {
    pub fn new(peer_id: PeerId) -> Result<Self, AppError> {
        let rng = rand::SystemRandom::new();
        let mut challenge = vec![0u8; 32];
        rng.fill(&mut challenge)
            .map_err(|_| CryptoError::AuthenticationFailed)?;
        
        Ok(Self {
            challenge,
            timestamp: SystemTime::now(),
            peer_id,
        })
    }
    
    pub fn is_expired(&self, timeout: Duration) -> bool {
        self.timestamp.elapsed().unwrap_or(Duration::ZERO) > timeout
    }
    
    pub fn verify_response(&self, response: &[u8], shared_key: &[u8]) -> bool {
        let expected_response = self.compute_response(shared_key);
        response == expected_response
    }
    
    pub fn compute_response(&self, shared_key: &[u8]) -> Vec<u8> {
        let mut context = digest::Context::new(&digest::SHA256);
        context.update(&self.challenge);
        context.update(shared_key);
        context.update(self.peer_id.0.as_bytes());
        context.finish().as_ref().to_vec()
    }
}

pub struct ChallengeManager {
    active_challenges: HashMap<PeerId, AuthChallenge>,
    challenge_timeout: Duration,
}

impl ChallengeManager {
    pub fn new() -> Self {
        Self {
            active_challenges: HashMap::new(),
            challenge_timeout: Duration::from_secs(60), // 1 minute timeout
        }
    }
    
    pub fn create_challenge(&mut self, peer_id: PeerId) -> Result<AuthChallenge, AppError> {
        let challenge = AuthChallenge::new(peer_id.clone())?;
        self.active_challenges.insert(peer_id, challenge.clone());
        Ok(challenge)
    }
    
    pub fn get_challenge(&self, peer_id: &PeerId) -> Option<&AuthChallenge> {
        self.active_challenges.get(peer_id)
    }
    
    pub fn verify_challenge_response(&mut self, peer_id: &PeerId, response: &[u8], shared_key: &[u8]) -> Result<bool, AppError> {
        let challenge = self.active_challenges.remove(peer_id)
            .ok_or_else(|| CryptoError::AuthenticationFailed)?;
        
        if challenge.is_expired(self.challenge_timeout) {
            return Ok(false);
        }
        
        Ok(challenge.verify_response(response, shared_key))
    }
    
    pub fn cleanup_expired_challenges(&mut self) {
        self.active_challenges.retain(|_, challenge| {
            !challenge.is_expired(self.challenge_timeout)
        });
    }
    
    pub fn get_active_challenge_count(&self) -> usize {
        self.active_challenges.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn test_auth_challenge_creation() {
        let peer_id = PeerId::new("test_peer".to_string());
        let challenge = AuthChallenge::new(peer_id.clone());
        
        assert!(challenge.is_ok());
        let challenge = challenge.unwrap();
        assert_eq!(challenge.peer_id, peer_id);
        assert_eq!(challenge.challenge.len(), 32);
        assert!(!challenge.is_expired(Duration::from_secs(60)));
    }

    #[test]
    fn test_challenge_expiration() {
        let peer_id = PeerId::new("test_peer".to_string());
        let mut challenge = AuthChallenge::new(peer_id).unwrap();
        
        // Simulate expired challenge
        challenge.timestamp = SystemTime::now() - Duration::from_secs(120);
        assert!(challenge.is_expired(Duration::from_secs(60)));
    }

    #[test]
    fn test_challenge_response_verification() {
        let peer_id = PeerId::new("test_peer".to_string());
        let challenge = AuthChallenge::new(peer_id).unwrap();
        let shared_key = b"test_shared_key";
        
        let response = challenge.compute_response(shared_key);
        assert!(challenge.verify_response(&response, shared_key));
        
        // Test with wrong key
        let wrong_key = b"wrong_key";
        assert!(!challenge.verify_response(&response, wrong_key));
    }

    #[test]
    fn test_challenge_manager_creation() {
        let manager = ChallengeManager::new();
        assert_eq!(manager.get_active_challenge_count(), 0);
    }

    #[test]
    fn test_challenge_manager_operations() {
        let mut manager = ChallengeManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        
        // Create challenge
        let challenge = manager.create_challenge(peer_id.clone());
        assert!(challenge.is_ok());
        assert_eq!(manager.get_active_challenge_count(), 1);
        
        // Get challenge
        let stored_challenge = manager.get_challenge(&peer_id);
        assert!(stored_challenge.is_some());
        
        // Verify response
        let shared_key = b"test_key";
        let response = stored_challenge.unwrap().compute_response(shared_key);
        let verification = manager.verify_challenge_response(&peer_id, &response, shared_key);
        assert!(verification.is_ok());
        assert!(verification.unwrap());
        
        // Challenge should be removed after verification
        assert_eq!(manager.get_active_challenge_count(), 0);
    }

    #[test]
    fn test_challenge_manager_cleanup() {
        let mut manager = ChallengeManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        
        // Create challenge and manually expire it
        let mut challenge = AuthChallenge::new(peer_id.clone()).unwrap();
        challenge.timestamp = SystemTime::now() - Duration::from_secs(120);
        manager.active_challenges.insert(peer_id, challenge);
        
        assert_eq!(manager.get_active_challenge_count(), 1);
        manager.cleanup_expired_challenges();
        assert_eq!(manager.get_active_challenge_count(), 0);
    }

    #[test]
    fn test_challenge_verification_with_expired_challenge() {
        let mut manager = ChallengeManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        
        // Create and immediately expire challenge
        let mut challenge = AuthChallenge::new(peer_id.clone()).unwrap();
        challenge.timestamp = SystemTime::now() - Duration::from_secs(120);
        let response = challenge.compute_response(b"test_key");
        manager.active_challenges.insert(peer_id.clone(), challenge);
        
        let result = manager.verify_challenge_response(&peer_id, &response, b"test_key");
        assert!(result.is_ok());
        assert!(!result.unwrap()); // Should be false due to expiration
    }
}