use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Key, Nonce,
};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use x25519_dalek::{PublicKey, StaticSecret};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EncryptedPayload {
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct WasmCryptoEngine {
    pub seed_bytes: [u8; 32],
    secret: StaticSecret,
    pub public_key: PublicKey,
    pub public_key_bytes: [u8; 32],
    pub public_key_hex: String,
    session_keys: HashMap<String, [u8; 32]>,
}

#[allow(dead_code)]
impl WasmCryptoEngine {
    pub fn new() -> Result<Self, String> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).map_err(|e| format!("RNG failed: {}", e))?;
        Self::from_seed(seed)
    }

    pub fn from_seed(seed: [u8; 32]) -> Result<Self, String> {
        let secret = StaticSecret::from(seed);
        let public_key = PublicKey::from(&secret);
        let public_key_bytes = *public_key.as_bytes();
        let public_key_hex = hex_encode(&public_key_bytes);

        Ok(Self {
            seed_bytes: seed,
            secret,
            public_key,
            public_key_bytes,
            public_key_hex,
            session_keys: HashMap::new(),
        })
    }

    pub fn derive_session_key(&mut self, peer_id: &str, peer_public_key_bytes: &[u8; 32]) -> Result<[u8; 32], String> {
        let peer_public = PublicKey::from(*peer_public_key_bytes);
        let shared_secret = self.secret.diffie_hellman(&peer_public);

        // Derive 32-byte session key using HKDF-SHA256
        let hk = Hkdf::<Sha256>::new(None, shared_secret.as_bytes());
        let info = b"NebulaSync WebAssembly E2EE session key";
        let mut session_key = [0u8; 32];
        hk.expand(info, &mut session_key)
            .map_err(|e| format!("HKDF expand failed: {:?}", e))?;

        self.session_keys.insert(peer_id.to_string(), session_key);
        Ok(session_key)
    }

    pub fn encrypt(&self, peer_id: &str, plaintext: &[u8]) -> Result<EncryptedPayload, String> {
        let session_key = self
            .session_keys
            .get(peer_id)
            .ok_or_else(|| format!("No active session key for peer: {}", peer_id))?;

        let key = Key::<Aes256Gcm>::from_slice(session_key);
        let cipher = Aes256Gcm::new(key);

        let mut nonce_bytes = [0u8; 12];
        getrandom::getrandom(&mut nonce_bytes).map_err(|e| format!("Nonce RNG failed: {}", e))?;
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| format!("Encryption error: {:?}", e))?;

        Ok(EncryptedPayload {
            nonce: nonce_bytes,
            ciphertext,
        })
    }

    pub fn decrypt(&self, peer_id: &str, payload: &EncryptedPayload) -> Result<Vec<u8>, String> {
        let session_key = self
            .session_keys
            .get(peer_id)
            .ok_or_else(|| format!("No active session key for peer: {}", peer_id))?;

        let key = Key::<Aes256Gcm>::from_slice(session_key);
        let cipher = Aes256Gcm::new(key);
        let nonce = Nonce::from_slice(&payload.nonce);

        let plaintext = cipher
            .decrypt(nonce, payload.ciphertext.as_ref())
            .map_err(|e| format!("Decryption failed: {:?}", e))?;

        Ok(plaintext)
    }

    pub fn get_verification_code(&self, peer_id: &str) -> Option<String> {
        self.session_keys.get(peer_id).map(|k| {
            let mut hasher = Sha256::new();
            hasher.update(k);
            let result = hasher.finalize();
            // Generate 6-digit SAS code
            let num = u32::from_be_bytes([result[0], result[1], result[2], result[3]]) % 1_000_000;
            format!("{:06}", num)
        })
    }
}

pub fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}
