use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    RtcConfiguration, RtcDataChannel, RtcDataChannelInit, RtcIceCandidate, RtcIceCandidateInit,
    RtcIceServer, RtcPeerConnection, RtcSdpType, RtcSessionDescriptionInit,
};

#[allow(dead_code)]
pub struct WebRtcPeerConnection {
    pub connection: RtcPeerConnection,
    pub data_channel: Option<RtcDataChannel>,
}

#[allow(dead_code)]
impl WebRtcPeerConnection {
    pub fn new() -> Result<Self, String> {
        let config = RtcConfiguration::new();
        let ice_servers = js_sys::Array::new();
        
        let server = RtcIceServer::new();
        server.set_urls(&JsValue::from_str("stun:stun.l.google.com:19302"));
        ice_servers.push(&server);
        
        let server2 = RtcIceServer::new();
        server2.set_urls(&JsValue::from_str("stun:stun1.l.google.com:19302"));
        ice_servers.push(&server2);
        
        config.set_ice_servers(&ice_servers);

        let connection = RtcPeerConnection::new_with_configuration(&config)
            .map_err(|e| format!("Failed to create RtcPeerConnection: {:?}", e))?;

        Ok(Self {
            connection,
            data_channel: None,
        })
    }

    pub fn setup_data_channel(&mut self, label: &str) -> Result<RtcDataChannel, String> {
        let dc_init = RtcDataChannelInit::new();
        dc_init.set_ordered(true);

        let dc = self.connection.create_data_channel_with_data_channel_dict(label, &dc_init);
        self.data_channel = Some(dc.clone());
        Ok(dc)
    }

    pub async fn create_offer(&self) -> Result<String, String> {
        let offer = JsFuture::from(self.connection.create_offer())
            .await
            .map_err(|e| format!("Create offer failed: {:?}", e))?;

        let desc = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
        let sdp = js_sys::Reflect::get(&offer, &JsValue::from_str("sdp"))
            .map_err(|e| format!("{:?}", e))?
            .as_string()
            .unwrap_or_default();
        desc.set_sdp(&sdp);

        JsFuture::from(self.connection.set_local_description(&desc))
            .await
            .map_err(|e| format!("Set local description failed: {:?}", e))?;

        Ok(sdp)
    }

    pub async fn handle_offer_and_create_answer(&self, offer_sdp: &str) -> Result<String, String> {
        let remote_desc = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
        remote_desc.set_sdp(offer_sdp);

        JsFuture::from(self.connection.set_remote_description(&remote_desc))
            .await
            .map_err(|e| format!("Set remote offer failed: {:?}", e))?;

        let answer = JsFuture::from(self.connection.create_answer())
            .await
            .map_err(|e| format!("Create answer failed: {:?}", e))?;

        let local_desc = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
        let sdp = js_sys::Reflect::get(&answer, &JsValue::from_str("sdp"))
            .map_err(|e| format!("{:?}", e))?
            .as_string()
            .unwrap_or_default();
        local_desc.set_sdp(&sdp);

        JsFuture::from(self.connection.set_local_description(&local_desc))
            .await
            .map_err(|e| format!("Set local answer failed: {:?}", e))?;

        Ok(sdp)
    }

    pub async fn handle_answer(&self, answer_sdp: &str) -> Result<(), String> {
        let remote_desc = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
        remote_desc.set_sdp(answer_sdp);

        JsFuture::from(self.connection.set_remote_description(&remote_desc))
            .await
            .map_err(|e| format!("Set remote answer failed: {:?}", e))?;

        Ok(())
    }

    pub async fn add_ice_candidate(&self, candidate_sdp: &str, sdp_mid: Option<&str>, sdp_m_line_index: Option<u16>) -> Result<(), String> {
        let init = RtcIceCandidateInit::new(candidate_sdp);
        if let Some(mid) = sdp_mid {
            init.set_sdp_mid(Some(mid));
        }
        if let Some(idx) = sdp_m_line_index {
            init.set_sdp_m_line_index(Some(idx));
        }

        let candidate = RtcIceCandidate::new(&init)
            .map_err(|e| format!("RtcIceCandidate error: {:?}", e))?;

        JsFuture::from(self.connection.add_ice_candidate_with_opt_rtc_ice_candidate(Some(&candidate)))
            .await
            .map_err(|e| format!("Add ICE candidate failed: {:?}", e))?;

        Ok(())
    }

    pub fn send_text(&self, text: &str) -> Result<(), String> {
        if let Some(ref dc) = self.data_channel {
            dc.send_with_str(text).map_err(|e| format!("DataChannel send failed: {:?}", e))
        } else {
            Err("DataChannel is not open".to_string())
        }
    }
}
