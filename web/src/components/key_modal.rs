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

    let copied_state = use_state(|| false);

    let on_close = {
        let cb = props.on_close.clone();
        Callback::from(move |_| cb.emit(()))
    };

    let on_copy_key = {
        let key = props.my_public_key_hex.clone();
        let copied = copied_state.clone();
        Callback::from(move |_| {
            if let Some(window) = web_sys::window() {
                let clipboard = window.navigator().clipboard();
                let _ = clipboard.write_text(&key);
                copied.set(true);
            }
        })
    };

    html! {
        <div class="modal-overlay" onclick={on_close.clone()}>
            <div class="modal-content" onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}>
                <div class="modal-header">
                    <h3 class="modal-title">{"Security & Key Agreement"}</h3>
                    <button class="btn-icon" onclick={on_close.clone()}>{"✕"}</button>
                </div>

                <div class="modal-body">
                    <div class="form-group">
                        <label class="form-label">{"Your Node Identity"}</label>
                        <div class="key-fingerprint-box" style="color: var(--text-primary);">
                            {format!("Node ID: {}", &props.my_peer_id)}
                        </div>
                    </div>

                    <div class="form-group">
                        <label class="form-label">{"Your X25519 Public Key (32 bytes)"}</label>
                        <div class="key-fingerprint-box">
                            {&props.my_public_key_hex}
                        </div>
                        <div style="display: flex; justify-content: flex-end; margin-top: 4px;">
                            <button class="btn-secondary" onclick={on_copy_key} style="padding: 4px 10px; font-size: 0.76rem;">
                                {if *copied_state { "Copied to clipboard ✓" } else { "Copy Public Key" }}
                            </button>
                        </div>
                    </div>

                    {
                        if let Some(ref peer) = props.active_peer {
                            html! {
                                <>
                                    <div class="form-group">
                                        <label class="form-label">{format!("Peer Public Key ({})", &peer.display_name)}</label>
                                        <div class="key-fingerprint-box">
                                            {&peer.public_key_hex}
                                        </div>
                                    </div>

                                    {
                                        if let Some(ref sas) = peer.sas_code {
                                            html! {
                                                <div class="form-group" style="background: rgba(16, 185, 129, 0.06); border: 1px solid rgba(16, 185, 129, 0.2); border-radius: var(--radius-sm); padding: 12px;">
                                                    <label class="form-label" style="color: var(--accent-emerald);">{"Safety Number (SAS 6-Digit Verification)"}</label>
                                                    <div style="font-family: var(--font-mono); font-size: 1.4rem; font-weight: 600; color: #ffffff; letter-spacing: 3px; text-align: center; margin: 6px 0;">
                                                        {sas}
                                                    </div>
                                                    <p style="font-size: 0.72rem; color: var(--text-muted); text-align: center;">
                                                        {"Compare this number with your peer to verify encryption integrity."}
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
