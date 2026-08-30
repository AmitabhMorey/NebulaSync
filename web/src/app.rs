use sha2::{Digest, Sha256};
use yew::prelude::*;

use crate::components::{
    auth_screen::AuthScreen, chat_window::ChatWindow, connect_modal::ConnectModal,
    file_transfer::FileTransfer, header::Header, key_modal::KeyModal, lock_screen::LockScreen,
    message_input::MessageInput, sidebar::Sidebar,
};
use crate::crypto::engine::WasmCryptoEngine;
use crate::state::{AppState, AuthState, ChatMessage, FileTransferItem, PeerItem, PeerStatus, TransferStatus};

const STORAGE_USERNAME: &str = "nebulasync_username";
const STORAGE_SEED: &str = "nebulasync_seed_hex";
const STORAGE_PIN_HASH: &str = "nebulasync_pin_hash";

#[function_component(App)]
pub fn app() -> Html {
    let state = use_state(AppState::default);
    let crypto_engine = use_mut_ref(|| Option::<WasmCryptoEngine>::None);

    // Check localStorage on mount for saved identity
    {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        use_effect_with((), move |_| {
            if let Some(window) = web_sys::window() {
                if let Ok(Some(storage)) = window.local_storage() {
                    let saved_username = storage.get_item(STORAGE_USERNAME).unwrap_or(None);
                    let saved_seed = storage.get_item(STORAGE_SEED).unwrap_or(None);
                    let saved_pin_hash = storage.get_item(STORAGE_PIN_HASH).unwrap_or(None);

                    if let (Some(username), Some(seed_hex)) = (saved_username, saved_seed) {
                        if let Some(pin_hash) = saved_pin_hash {
                            let mut current = (*state).clone();
                            current.my_username = username.clone();
                            current.auth_state = AuthState::Locked { username, pin_hash };
                            state.set(current);
                        } else if let Ok(seed_bytes) = hex::decode_32(&seed_hex) {
                            if let Ok(engine) = WasmCryptoEngine::from_seed(seed_bytes) {
                                let mut current = (*state).clone();
                                current.my_username = username;
                                current.my_public_key_hex = engine.public_key_hex.clone();
                                current.my_private_seed_hex = seed_hex;
                                current.auth_state = AuthState::Authenticated;

                                // Setup demo peer key
                                setup_demo_peer(&mut current, &mut Some(engine.clone()));
                                *engine_ref.borrow_mut() = Some(engine);
                                state.set(current);
                            }
                        }
                    }
                }
            }
            || ()
        });
    }

    let on_create_identity = {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        Callback::from(move |(username, pin_opt): (String, Option<String>)| {
            if let Ok(engine) = WasmCryptoEngine::new() {
                let seed_hex = hex::encode(&engine.seed_bytes);
                let pub_hex = engine.public_key_hex.clone();

                // Save to localStorage
                if let Some(window) = web_sys::window() {
                    if let Ok(Some(storage)) = window.local_storage() {
                        let _ = storage.set_item(STORAGE_USERNAME, &username);
                        let _ = storage.set_item(STORAGE_SEED, &seed_hex);
                        if let Some(ref pin) = pin_opt {
                            let pin_hash = hash_pin(pin);
                            let _ = storage.set_item(STORAGE_PIN_HASH, &pin_hash);
                        } else {
                            let _ = storage.remove_item(STORAGE_PIN_HASH);
                        }
                    }
                }

                let mut current = (*state).clone();
                current.my_username = username;
                current.my_public_key_hex = pub_hex;
                current.my_private_seed_hex = seed_hex;
                current.auth_state = AuthState::Authenticated;

                setup_demo_peer(&mut current, &mut Some(engine.clone()));
                *engine_ref.borrow_mut() = Some(engine);
                state.set(current);
            }
        })
    };

    let on_import_identity = {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        Callback::from(move |(username, seed_hex, pin_opt): (String, String, Option<String>)| {
            if let Ok(seed_bytes) = hex::decode_32(&seed_hex) {
                if let Ok(engine) = WasmCryptoEngine::from_seed(seed_bytes) {
                    let pub_hex = engine.public_key_hex.clone();

                    if let Some(window) = web_sys::window() {
                        if let Ok(Some(storage)) = window.local_storage() {
                            let _ = storage.set_item(STORAGE_USERNAME, &username);
                            let _ = storage.set_item(STORAGE_SEED, &seed_hex);
                            if let Some(ref pin) = pin_opt {
                                let pin_hash = hash_pin(pin);
                                let _ = storage.set_item(STORAGE_PIN_HASH, &pin_hash);
                            }
                        }
                    }

                    let mut current = (*state).clone();
                    current.my_username = username;
                    current.my_public_key_hex = pub_hex;
                    current.my_private_seed_hex = seed_hex;
                    current.auth_state = AuthState::Authenticated;

                    setup_demo_peer(&mut current, &mut Some(engine.clone()));
                    *engine_ref.borrow_mut() = Some(engine);
                    state.set(current);
                }
            }
        })
    };

    let on_quick_session = {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        Callback::from(move |_| {
            if let Ok(engine) = WasmCryptoEngine::new() {
                let pub_hex = engine.public_key_hex.clone();
                let seed_hex = hex::encode(&engine.seed_bytes);

                let mut current = (*state).clone();
                current.my_username = format!("Guest-{}", &current.my_peer_id[5..]);
                current.my_public_key_hex = pub_hex;
                current.my_private_seed_hex = seed_hex;
                current.auth_state = AuthState::Authenticated;

                setup_demo_peer(&mut current, &mut Some(engine.clone()));
                *engine_ref.borrow_mut() = Some(engine);
                state.set(current);
            }
        })
    };

    let on_unlock = {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        Callback::from(move |pin: String| {
            let mut current = (*state).clone();
            if let AuthState::Locked { ref username, ref pin_hash } = current.auth_state {
                let computed_hash = hash_pin(&pin);
                if &computed_hash == pin_hash {
                    if let Some(window) = web_sys::window() {
                        if let Ok(Some(storage)) = window.local_storage() {
                            if let Ok(Some(seed_hex)) = storage.get_item(STORAGE_SEED) {
                                if let Ok(seed_bytes) = hex::decode_32(&seed_hex) {
                                    if let Ok(engine) = WasmCryptoEngine::from_seed(seed_bytes) {
                                        current.my_username = username.clone();
                                        current.my_public_key_hex = engine.public_key_hex.clone();
                                        current.my_private_seed_hex = seed_hex;
                                        current.auth_state = AuthState::Authenticated;

                                        setup_demo_peer(&mut current, &mut Some(engine.clone()));
                                        *engine_ref.borrow_mut() = Some(engine);
                                        state.set(current);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        })
    };

    let on_lock_session = {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        Callback::from(move |_| {
            let mut current = (*state).clone();
            *engine_ref.borrow_mut() = None;

            if let Some(window) = web_sys::window() {
                if let Ok(Some(storage)) = window.local_storage() {
                    let pin_hash_opt = storage.get_item(STORAGE_PIN_HASH).unwrap_or(None);
                    if let Some(pin_hash) = pin_hash_opt {
                        current.auth_state = AuthState::Locked {
                            username: current.my_username.clone(),
                            pin_hash,
                        };
                    } else {
                        current.auth_state = AuthState::Unauthenticated;
                    }
                }
            } else {
                current.auth_state = AuthState::Unauthenticated;
            }

            state.set(current);
        })
    };

    let on_reset_identity = {
        let state = state.clone();
        let engine_ref = crypto_engine.clone();
        Callback::from(move |_| {
            if let Some(window) = web_sys::window() {
                if let Ok(Some(storage)) = window.local_storage() {
                    let _ = storage.remove_item(STORAGE_USERNAME);
                    let _ = storage.remove_item(STORAGE_SEED);
                    let _ = storage.remove_item(STORAGE_PIN_HASH);
                }
            }
            *engine_ref.borrow_mut() = None;
            let mut current = AppState::default();
            current.auth_state = AuthState::Unauthenticated;
            state.set(current);
        })
    };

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
                
                let _ = if let Some(ref mut engine) = *engine_ref.borrow_mut() {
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
                    progress: 0.2,
                    is_upload: true,
                    status: TransferStatus::Transferring,
                    peer_id: active_id.clone(),
                };
                current.transfers.push(new_transfer);
                state.set(current.clone());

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

            let mut sas = None;
            if let Some(ref mut engine) = *engine_ref.borrow_mut() {
                if let Ok(key_bytes) = hex::decode_32(&peer_key_hex) {
                    let _ = engine.derive_session_key(&peer_id, &key_bytes);
                    sas = engine.get_verification_code(&peer_id);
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

    // Render corresponding screen based on AuthState
    match state.auth_state {
        AuthState::Unauthenticated => {
            html! {
                <AuthScreen
                    on_create_identity={on_create_identity}
                    on_import_identity={on_import_identity}
                    on_quick_session={on_quick_session}
                />
            }
        }
        AuthState::Locked { ref username, .. } => {
            html! {
                <LockScreen
                    username={username.clone()}
                    on_unlock={on_unlock}
                    on_reset={on_reset_identity}
                />
            }
        }
        AuthState::Authenticated => {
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
                        on_lock_session={on_lock_session}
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
    }
}

fn setup_demo_peer(state: &mut AppState, engine_opt: &mut Option<WasmCryptoEngine>) {
    if let Some(ref mut engine) = engine_opt {
        if let Ok(bytes) = hex::decode_32(&state.peers[0].public_key_hex) {
            let _ = engine.derive_session_key(&state.peers[0].id, &bytes);
            state.peers[0].sas_code = engine.get_verification_code(&state.peers[0].id);
        }
    }
}

fn hash_pin(pin: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(pin.as_bytes());
    hex::encode(&hasher.finalize())
}

mod hex {
    pub fn encode(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{:02x}", b)).collect()
    }

    pub fn decode_32(hex_str: &str) -> Result<[u8; 32], ()> {
        let s = hex_str.trim();
        if s.len() != 64 {
            return Err(());
        }
        let vec: Vec<u8> = (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| ()))
            .collect::<Result<_, _>>()?;

        let mut arr = [0u8; 32];
        arr.copy_from_slice(&vec);
        Ok(arr)
    }
}
