use std::collections::HashMap;
use std::time::{SystemTime, Duration};
use uuid::Uuid;
use crate::messaging::types::PeerId;
use crate::crypto::keys::SessionKey;
use crate::utils::errors::{AppError, CryptoError};

#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub session_id: Uuid,
    pub peer_id: PeerId,
    pub session_key: SessionKey,
    pub created_at: SystemTime,
    pub last_activity: SystemTime,
    pub is_authenticated: bool,
}

impl SessionInfo {
    pub fn new(peer_id: PeerId, session_key: SessionKey) -> Self {
        let now = SystemTime::now();
        Self {
            session_id: Uuid::new_v4(),
            peer_id,
            session_key,
            created_at: now,
            last_activity: now,
            is_authenticated: false,
        }
    }
    
    pub fn authenticate(&mut self) {
        self.is_authenticated = true;
        self.update_activity();
    }
    
    pub fn update_activity(&mut self) {
        self.last_activity = SystemTime::now();
    }
    
    pub fn is_expired(&self, timeout: Duration) -> bool {
        self.last_activity.elapsed().unwrap_or(Duration::ZERO) > timeout
    }
    
    pub fn session_age(&self) -> Duration {
        self.created_at.elapsed().unwrap_or(Duration::ZERO)
    }
}

pub struct SessionManager {
    pub sessions: HashMap<PeerId, SessionInfo>,
    session_timeout: Duration,
    max_session_age: Duration,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
            session_timeout: Duration::from_secs(300), // 5 minutes inactivity timeout
            max_session_age: Duration::from_secs(3600), // 1 hour max session age
        }
    }
    
    pub fn create_session(&mut self, peer_id: PeerId, session_key: SessionKey) -> Result<Uuid, AppError> {
        let session = SessionInfo::new(peer_id.clone(), session_key);
        let session_id = session.session_id;
        self.sessions.insert(peer_id, session);
        Ok(session_id)
    }
    
    pub fn authenticate_session(&mut self, peer_id: &PeerId) -> Result<(), AppError> {
        let session = self.sessions.get_mut(peer_id)
            .ok_or_else(|| CryptoError::AuthenticationFailed)?;
        
        if session.is_expired(self.session_timeout) {
            self.sessions.remove(peer_id);
            return Err(CryptoError::AuthenticationFailed.into());
        }
        
        session.authenticate();
        Ok(())
    }
    
    pub fn get_session(&mut self, peer_id: &PeerId) -> Option<&mut SessionInfo> {
        // Check if session exists and is valid
        let should_remove = if let Some(session) = self.sessions.get(peer_id) {
            session.is_expired(self.session_timeout) || session.session_age() > self.max_session_age
        } else {
            return None;
        };
        
        if should_remove {
            self.sessions.remove(peer_id);
            return None;
        }
        
        // Now we can safely get mutable reference and update activity
        if let Some(session) = self.sessions.get_mut(peer_id) {
            session.update_activity();
            Some(session)
        } else {
            None
        }
    }
    
    pub fn get_session_key(&mut self, peer_id: &PeerId) -> Option<&SessionKey> {
        self.get_session(peer_id).map(|session| &session.session_key)
    }
    
    pub fn is_authenticated(&mut self, peer_id: &PeerId) -> bool {
        self.get_session(peer_id)
            .map(|session| session.is_authenticated)
            .unwrap_or(false)
    }
    
    pub fn remove_session(&mut self, peer_id: &PeerId) -> Option<SessionInfo> {
        self.sessions.remove(peer_id)
    }
    
    pub fn cleanup_expired_sessions(&mut self) {
        let session_timeout = self.session_timeout;
        let max_session_age = self.max_session_age;
        
        self.sessions.retain(|_, session| {
            !session.is_expired(session_timeout) && session.session_age() <= max_session_age
        });
    }
    
    pub fn get_active_sessions(&self) -> Vec<PeerId> {
        self.sessions.keys().cloned().collect()
    }
    
    pub fn get_authenticated_sessions(&self) -> Vec<PeerId> {
        self.sessions.iter()
            .filter(|(_, session)| session.is_authenticated)
            .map(|(peer_id, _)| peer_id.clone())
            .collect()
    }
    
    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }
    
    pub fn authenticated_session_count(&self) -> usize {
        self.sessions.values()
            .filter(|session| session.is_authenticated)
            .count()
    }
}

pub trait AuthenticationProtocol {
    async fn initiate_authentication(&mut self, peer_id: PeerId, shared_key: &[u8]) -> Result<Vec<u8>, AppError>;
    async fn respond_to_challenge(&self, challenge: &[u8], shared_key: &[u8], peer_id: &PeerId) -> Result<Vec<u8>, AppError>;
    async fn verify_authentication(&mut self, peer_id: &PeerId, response: &[u8], shared_key: &[u8]) -> Result<bool, AppError>;
}

pub struct MutualAuthenticator {
    challenge_manager: crate::auth::challenge::ChallengeManager,
    session_manager: SessionManager,
}

impl MutualAuthenticator {
    pub fn new() -> Self {
        Self {
            challenge_manager: crate::auth::challenge::ChallengeManager::new(),
            session_manager: SessionManager::new(),
        }
    }
    
    pub fn get_session_manager(&mut self) -> &mut SessionManager {
        &mut self.session_manager
    }
    
    pub fn cleanup(&mut self) {
        self.challenge_manager.cleanup_expired_challenges();
        self.session_manager.cleanup_expired_sessions();
    }
}

impl AuthenticationProtocol for MutualAuthenticator {
    async fn initiate_authentication(&mut self, peer_id: PeerId, _shared_key: &[u8]) -> Result<Vec<u8>, AppError> {
        let challenge = self.challenge_manager.create_challenge(peer_id)?;
        Ok(challenge.challenge)
    }
    
    async fn respond_to_challenge(&self, challenge: &[u8], shared_key: &[u8], peer_id: &PeerId) -> Result<Vec<u8>, AppError> {
        use ring::digest;
        
        let mut context = digest::Context::new(&digest::SHA256);
        context.update(challenge);
        context.update(shared_key);
        context.update(peer_id.0.as_bytes());
        let response = context.finish();
        
        Ok(response.as_ref().to_vec())
    }
    
    async fn verify_authentication(&mut self, peer_id: &PeerId, response: &[u8], shared_key: &[u8]) -> Result<bool, AppError> {
        let is_valid = self.challenge_manager.verify_challenge_response(peer_id, response, shared_key)?;
        
        if is_valid {
            self.session_manager.authenticate_session(peer_id)?;
        }
        
        Ok(is_valid)
    }
}#[
cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_info_creation() {
        let peer_id = PeerId::new("test_peer".to_string());
        let session_key = SessionKey::new([1u8; 32]);
        let session = SessionInfo::new(peer_id.clone(), session_key);
        
        assert_eq!(session.peer_id, peer_id);
        assert!(!session.is_authenticated);
        assert!(!session.is_expired(Duration::from_secs(300)));
    }

    #[test]
    fn test_session_authentication() {
        let peer_id = PeerId::new("test_peer".to_string());
        let session_key = SessionKey::new([1u8; 32]);
        let mut session = SessionInfo::new(peer_id, session_key);
        
        assert!(!session.is_authenticated);
        session.authenticate();
        assert!(session.is_authenticated);
    }

    #[test]
    fn test_session_expiration() {
        let peer_id = PeerId::new("test_peer".to_string());
        let session_key = SessionKey::new([1u8; 32]);
        let mut session = SessionInfo::new(peer_id, session_key);
        
        // Simulate expired session
        session.last_activity = SystemTime::now() - Duration::from_secs(400);
        assert!(session.is_expired(Duration::from_secs(300)));
    }

    #[test]
    fn test_session_manager_creation() {
        let manager = SessionManager::new();
        assert_eq!(manager.session_count(), 0);
        assert_eq!(manager.authenticated_session_count(), 0);
    }

    #[test]
    fn test_session_manager_operations() {
        let mut manager = SessionManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let session_key = SessionKey::new([1u8; 32]);
        
        // Create session
        let session_id = manager.create_session(peer_id.clone(), session_key);
        assert!(session_id.is_ok());
        assert_eq!(manager.session_count(), 1);
        assert_eq!(manager.authenticated_session_count(), 0);
        
        // Authenticate session
        let auth_result = manager.authenticate_session(&peer_id);
        assert!(auth_result.is_ok());
        assert_eq!(manager.authenticated_session_count(), 1);
        
        // Check authentication status
        assert!(manager.is_authenticated(&peer_id));
        
        // Get session key
        let key = manager.get_session_key(&peer_id);
        assert!(key.is_some());
        
        // Remove session
        let removed = manager.remove_session(&peer_id);
        assert!(removed.is_some());
        assert_eq!(manager.session_count(), 0);
    }

    #[test]
    fn test_session_manager_cleanup() {
        let mut manager = SessionManager::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let session_key = SessionKey::new([1u8; 32]);
        
        // Create session and manually expire it
        manager.create_session(peer_id.clone(), session_key).unwrap();
        if let Some(session) = manager.sessions.get_mut(&peer_id) {
            session.last_activity = SystemTime::now() - Duration::from_secs(400);
        }
        
        assert_eq!(manager.session_count(), 1);
        manager.cleanup_expired_sessions();
        assert_eq!(manager.session_count(), 0);
    }

    #[test]
    fn test_session_manager_active_sessions() {
        let mut manager = SessionManager::new();
        let peer1 = PeerId::new("peer1".to_string());
        let peer2 = PeerId::new("peer2".to_string());
        let session_key = SessionKey::new([1u8; 32]);
        
        manager.create_session(peer1.clone(), session_key.clone()).unwrap();
        manager.create_session(peer2.clone(), session_key).unwrap();
        manager.authenticate_session(&peer1).unwrap();
        
        let active_sessions = manager.get_active_sessions();
        assert_eq!(active_sessions.len(), 2);
        
        let authenticated_sessions = manager.get_authenticated_sessions();
        assert_eq!(authenticated_sessions.len(), 1);
        assert!(authenticated_sessions.contains(&peer1));
    }

    #[tokio::test]
    async fn test_mutual_authenticator() {
        let mut authenticator = MutualAuthenticator::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let shared_key = b"test_shared_key";
        
        // Initiate authentication
        let challenge = authenticator.initiate_authentication(peer_id.clone(), shared_key).await;
        assert!(challenge.is_ok());
        
        let challenge_bytes = challenge.unwrap();
        assert_eq!(challenge_bytes.len(), 32);
        
        // Respond to challenge
        let response = authenticator.respond_to_challenge(&challenge_bytes, shared_key, &peer_id).await;
        assert!(response.is_ok());
        
        // Note: This test doesn't complete the full authentication flow
        // because we'd need to set up a proper session first
    }

    #[tokio::test]
    async fn test_challenge_response_generation() {
        let authenticator = MutualAuthenticator::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let challenge = vec![1, 2, 3, 4, 5];
        let shared_key = b"test_key";
        
        let response = authenticator.respond_to_challenge(&challenge, shared_key, &peer_id).await;
        assert!(response.is_ok());
        
        let response_bytes = response.unwrap();
        assert_eq!(response_bytes.len(), 32); // SHA256 output length
    }

    #[test]
    fn test_authenticator_cleanup() {
        let mut authenticator = MutualAuthenticator::new();
        
        // Test that cleanup doesn't panic
        authenticator.cleanup();
        
        // Verify we can still access the session manager
        let session_manager = authenticator.get_session_manager();
        assert_eq!(session_manager.session_count(), 0);
    }
}