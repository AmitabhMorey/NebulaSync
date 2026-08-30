use yew::prelude::*;
use crate::state::PeerItem;

#[derive(Properties, PartialEq)]
pub struct KeyModalProps {
    pub is_open: bool,
    pub my_public_key_hex: String,
    pub my_peer_id: String,
    pub active_peer: Option<PeerItem>,
    pub on_close: Callback<()>,
}

#[function_component(KeyModal)]
pub fn key_modal(props: &KeyModalProps) -> Html {
    if !props.is_open {
        return html! {};
    }

    let on_close = {
        let cb = props.on_close.clone();
        Callback::from(move |_| cb.emit(()))
    };

    let on_copy_key = {
        let key = props.my_public_key_hex.clone();
        Callback::from(move |_| {
            if let Some(window) = web_sys::window() {
                let clipboard = window.navigator().clipboard();
                let _ = clipboard.write_text(&key);
            }
        })
    };

    html! {
        <div class="modal-overlay" onclick={on_close.clone()}>
            <div class="modal-content" onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}>
                <div class="modal-header">
                    <h3 class="modal-title">{"🔐 Cryptographic Identity & Verification"}</h3>
                    <button class="btn-icon" onclick={on_close.clone()}>{"✕"}</button>
                </div>

                <div class="modal-body">
                    <div class="form-group">
                        <label class="form-label">{"Your Node Identity"}</label>
                        <div class="key-fingerprint-box" style="color: var(--primary-light);">
                            {format!("Node ID: {}", &props.my_peer_id)}
                        </div>
                    </div>

                    <div class="form-group">
                        <label class="form-label">{"Your X25519 Public Key (32-byte ECDH)"}</label>
                        <div class="key-fingerprint-box">
                            {&props.my_public_key_hex}
                        </div>
                        <button class="btn-secondary" onclick={on_copy_key} style="margin-top: 6px; padding: 6px 12px; font-size: 0.8rem;">
                            {"📋 Copy My Public Key"}
                        </button>
                    </div>

                    {
                        if let Some(ref peer) = props.active_peer {
                            html! {
                                <>
                                    <div class="form-group">
                                        <label class="form-label">{format!("Active Peer Public Key ({})", &peer.display_name)}</label>
                                        <div class="key-fingerprint-box">
                                            {&peer.public_key_hex}
                                        </div>
                                    </div>

                                    {
                                        if let Some(ref sas) = peer.sas_code {
                                            html! {
                                                <div class="form-group" style="background: rgba(16, 185, 129, 0.1); border: 1px dashed var(--accent-emerald); border-radius: var(--radius-md); padding: 14px;">
                                                    <label class="form-label" style="color: var(--accent-emerald);">{"Safety Number (SAS 6-Digit Verification)"}</label>
                                                    <div style="font-family: var(--font-mono); font-size: 1.6rem; font-weight: 700; color: #ffffff; letter-spacing: 4px; text-align: center; margin: 8px 0;">
                                                        {sas}
                                                    </div>
                                                    <p style="font-size: 0.75rem; color: var(--text-secondary); text-align: center;">
                                                        {"Compare this number with your peer to guarantee no Man-in-the-Middle (MITM) attack exists."}
                                                    </p>
                                                </div>
                                            }
                                        } else {
                                            html! {}
                                        }
                                    }
                                </>
                            }
                        } else {
                            html! {}
                        }
                    }
                </div>

                <div class="modal-footer">
                    <button class="btn-primary" onclick={on_close}>{"Done"}</button>
                </div>
            </div>
        </div>
    }
}
