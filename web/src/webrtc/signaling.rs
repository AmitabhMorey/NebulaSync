use serde::{Deserialize, Serialize};

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum SignalingPayload {
    Offer {
        sdp: String,
        sender_peer_id: String,
        public_key_hex: String,
    },
    Answer {
        sdp: String,
        sender_peer_id: String,
        public_key_hex: String,
    },
    IceCandidate {
        candidate: String,
        sdp_mid: Option<String>,
        sdp_m_line_index: Option<u16>,
    },
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct P2PInvite {
    pub payload: SignalingPayload,
    pub created_at: u64,
}

#[allow(dead_code)]
impl P2PInvite {
    pub fn encode_to_string(&self) -> Result<String, String> {
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        Ok(base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            json.as_bytes(),
        ))
    }

    pub fn decode_from_string(encoded: &str) -> Result<Self, String> {
        let trimmed = encoded.trim();
        let bytes = base64::Engine::decode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            trimmed,
        ).map_err(|e| format!("Invalid base64 invite: {}", e))?;
        
        let json = String::from_utf8(bytes).map_err(|e| format!("Invalid UTF-8: {}", e))?;
        serde_json::from_str(&json).map_err(|e| format!("Invalid invite JSON: {}", e))
    }
}
