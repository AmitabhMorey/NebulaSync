use yew::prelude::*;

use crate::components::{
    chat_window::ChatWindow, connect_modal::ConnectModal, file_transfer::FileTransfer,
    header::Header, key_modal::KeyModal, message_input::MessageInput, sidebar::Sidebar,
};
use crate::crypto::engine::WasmCryptoEngine;
use crate::state::{AppState, ChatMessage, FileTransferItem, PeerItem, PeerStatus, TransferStatus};

#[function_component(App)]
pub fn app() -> Html {
    let state = use_state(AppState::default);
    let crypto_engine = use_mut_ref(|| WasmCryptoEngine::new().ok());

    // Initialize crypto engine on mount
    {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        use_effect_with((), move |_| {
            if let Some(ref mut engine) = *engine_ref.borrow_mut() {
                let mut current = (*state).clone();
                current.my_public_key_hex = engine.public_key_hex.clone();

                // Derive key for the demo peer
                let mut demo_key_bytes = [0u8; 32];
                if let Ok(bytes) = hex::decode(&current.peers[0].public_key_hex) {
                    if bytes.len() == 32 {
                        demo_key_bytes.copy_from_slice(&bytes);
                        let _ = engine.derive_session_key(&current.peers[0].id, &demo_key_bytes);
                        current.peers[0].sas_code = engine.get_verification_code(&current.peers[0].id);
                    }
                }

                state.set(current);
            }
            || ()
        });
    }

    let on_select_peer = {
        let state = state.clone();
        Callback::from(move |peer_id: String| {
            let mut current = (*state).clone();
            current.active_peer_id = Some(peer_id);
            state.set(current);
        })
    };

    let on_open_connect = {
        let state = state.clone();
        Callback::from(move |_| {
            let mut current = (*state).clone();
            current.is_connect_modal_open = true;
            state.set(current);
        })
    };

    let on_close_connect = {
        let state = state.clone();
        Callback::from(move |_| {
            let mut current = (*state).clone();
            current.is_connect_modal_open = false;
            state.set(current);
        })
    };

    let on_open_keys = {
        let state = state.clone();
        Callback::from(move |_| {
            let mut current = (*state).clone();
            current.is_key_modal_open = true;
            state.set(current);
        })
    };

    let on_close_keys = {
        let state = state.clone();
        Callback::from(move |_| {
            let mut current = (*state).clone();
            current.is_key_modal_open = false;
            state.set(current);
        })
    };

    let on_send_message = {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        Callback::from(move |content: String| {
            let mut current = (*state).clone();
            if let Some(ref active_id) = current.active_peer_id {
                let peer_id = active_id.clone();
                let seq = current.messages.get(&peer_id).map(|m| m.len() as u64 + 1).unwrap_or(1);
                
                // In-browser AES-256-GCM encryption
                let _encrypted = if let Some(ref mut engine) = *engine_ref.borrow_mut() {
                    engine.encrypt(&peer_id, content.as_bytes()).ok()
                } else {
                    None
                };

                let new_msg = ChatMessage {
                    id: format!("msg-{}", uuid::Uuid::new_v4()),
                    sender: current.my_peer_id.clone(),
                    content: content.clone(),
                    timestamp: "Just now".to_string(),
                    is_outgoing: true,
                    is_encrypted: true,
                    sequence_number: seq,
                };

                current.messages.entry(peer_id.clone()).or_default().push(new_msg);
                state.set(current.clone());

                // Simulated automated peer response after 1s for interactive demo
                let state_clone = state.clone();
                let peer_id_clone = peer_id.clone();
                gloo_timers::callback::Timeout::new(1000, move || {
                    let mut s = (*state_clone).clone();
                    let response_msg = ChatMessage {
                        id: format!("msg-{}", uuid::Uuid::new_v4()),
                        sender: peer_id_clone.clone(),
                        content: format!("E2EE Acknowledged: \"{}\" received and verified via AES-256-GCM tag.", content),
                        timestamp: "Just now".to_string(),
                        is_outgoing: false,
                        is_encrypted: true,
                        sequence_number: seq + 1,
                    };
                    s.messages.entry(peer_id_clone).or_default().push(response_msg);
                    state_clone.set(s);
                }).forget();
            }
        })
    };

    let on_attach_file = {
        let state = state.clone();
        Callback::from(move |_| {
            let mut current = (*state).clone();
            if let Some(ref active_id) = current.active_peer_id {
                let new_transfer = FileTransferItem {
                    id: format!("tx-{}", uuid::Uuid::new_v4()),
                    filename: "encrypted_document.pdf".to_string(),
                    size_formatted: "4.8 MB".to_string(),
                    progress: 0.15,
                    is_upload: true,
                    status: TransferStatus::Transferring,
                    peer_id: active_id.clone(),
                };
                current.transfers.push(new_transfer);
                state.set(current.clone());

                // Simulate progressive chunk streaming
                let state_clone = state.clone();
                gloo_timers::callback::Timeout::new(1200, move || {
                    let mut s = (*state_clone).clone();
                    if let Some(tx) = s.transfers.last_mut() {
                        tx.progress = 1.0;
                        tx.status = TransferStatus::Completed;
                    }
                    state_clone.set(s);
                }).forget();
            }
        })
    };

    let on_connect_peer = {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        Callback::from(move |(peer_name, peer_key_hex): (String, String)| {
            let mut current = (*state).clone();
            let peer_id = format!("peer-{}", &uuid::Uuid::new_v4().to_string()[..8]);

            // Decode peer public key bytes & derive session key
            let mut sas = None;
            if let Some(ref mut engine) = *engine_ref.borrow_mut() {
                let mut key_bytes = [0u8; 32];
                if let Ok(bytes) = hex::decode(&peer_key_hex) {
                    if bytes.len() == 32 {
                        key_bytes.copy_from_slice(&bytes);
                        let _ = engine.derive_session_key(&peer_id, &key_bytes);
                        sas = engine.get_verification_code(&peer_id);
                    }
                }
            }

            let new_peer = PeerItem {
                id: peer_id.clone(),
                display_name: peer_name,
                status: PeerStatus::Online,
                public_key_hex: peer_key_hex,
                unread_count: 0,
                is_connected: true,
                sas_code: sas,
            };

            current.peers.push(new_peer);
            current.active_peer_id = Some(peer_id.clone());
            current.messages.entry(peer_id).or_default();
            state.set(current);
        })
    };

    let active_peer = state
        .active_peer_id
        .as_ref()
        .and_then(|id| state.peers.iter().find(|p| &p.id == id).cloned());

    let active_messages = state
        .active_peer_id
        .as_ref()
        .and_then(|id| state.messages.get(id).cloned())
        .unwrap_or_default();

    html! {
        <div class="app-container">
            <Header
                username={state.my_username.clone()}
                peer_id={state.my_peer_id.clone()}
                on_open_connect={on_open_connect.clone()}
                on_open_keys={on_open_keys.clone()}
            />

            <main class="app-main">
                <Sidebar
                    peers={state.peers.clone()}
                    active_peer_id={state.active_peer_id.clone()}
                    on_select_peer={on_select_peer}
                    on_open_connect={on_open_connect.clone()}
                />

                <section style="display: flex; flex-direction: column; flex: 1; overflow: hidden;">
                    <ChatWindow
                        peer={active_peer.clone()}
                        messages={active_messages}
                        on_open_keys={on_open_keys.clone()}
                    />

                    <FileTransfer
                        transfers={state.transfers.clone()}
                    />

                    <MessageInput
                        on_send_message={on_send_message}
                        on_attach_file={on_attach_file}
                    />
                </section>
            </main>

            <KeyModal
                is_open={state.is_key_modal_open}
                my_public_key_hex={state.my_public_key_hex.clone()}
                my_peer_id={state.my_peer_id.clone()}
                active_peer={active_peer}
                on_close={on_close_keys}
            />

            <ConnectModal
                is_open={state.is_connect_modal_open}
                my_peer_id={state.my_peer_id.clone()}
                my_public_key_hex={state.my_public_key_hex.clone()}
                on_close={on_close_connect}
                on_connect_peer={on_connect_peer}
            />
        </div>
    }
}

mod hex {
    pub fn decode(hex_str: &str) -> Result<Vec<u8>, ()> {
        let s = hex_str.trim();
        if s.len() % 2 != 0 {
            return Err(());
        }
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| ()))
            .collect()
    }
}
