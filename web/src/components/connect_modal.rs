use web_sys::HtmlInputElement;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct ConnectModalProps {
    pub is_open: bool,
    pub my_peer_id: String,
    pub my_public_key_hex: String,
    pub on_close: Callback<()>,
    pub on_connect_peer: Callback<(String, String)>,
}

#[function_component(ConnectModal)]
pub fn connect_modal(props: &ConnectModalProps) -> Html {
    if !props.is_open {
        return html! {};
    }

    let peer_name_state = use_state(String::new);
    let peer_key_state = use_state(String::new);

    let on_close = {
        let cb = props.on_close.clone();
        Callback::from(move |_| cb.emit(()))
    };

    let on_name_input = {
        let state = peer_name_state.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlInputElement = e.target_unchecked_into();
            state.set(target.value());
        })
    };

    let on_key_input = {
        let state = peer_key_state.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlInputElement = e.target_unchecked_into();
            state.set(target.value());
        })
    };

    let on_connect = {
        let name_state = peer_name_state.clone();
        let key_state = peer_key_state.clone();
        let on_connect_cb = props.on_connect_peer.clone();
        let close_cb = props.on_close.clone();

        Callback::from(move |_| {
            let name = (*name_state).trim().to_string();
            let key = (*key_state).trim().to_string();
            if !name.is_empty() && !key.is_empty() {
                on_connect_cb.emit((name, key));
                close_cb.emit(());
            }
        })
    };

    html! {
        <div class="modal-overlay" onclick={on_close.clone()}>
            <div class="modal-content" onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}>
                <div class="modal-header">
                    <h3 class="modal-title">{"🔗 Connect to a Peer"}</h3>
                    <button class="btn-icon" onclick={on_close.clone()}>{"✕"}</button>
                </div>

                <div class="modal-body">
                    <p style="font-size: 0.85rem; color: var(--text-secondary); line-height: 1.4;">
                        {"Exchange public keys with your peer to establish a direct, zero-knowledge WebRTC P2P channel."}
                    </p>

                    <div class="form-group">
                        <label class="form-label">{"Peer Display Name or Node ID"}</label>
                        <input 
                            id="input-peer-name"
                            class="form-input" 
                            type="text" 
                            placeholder="e.g. Alice or node-a1b2c3d4"
                            value={(*peer_name_state).clone()}
                            oninput={on_name_input}
                        />
                    </div>

                    <div class="form-group">
                        <label class="form-label">{"Peer X25519 Public Key (Hex)"}</label>
                        <input 
                            id="input-peer-key"
                            class="form-input" 
                            type="text" 
                            placeholder="64-character hex public key"
                            value={(*peer_key_state).clone()}
                            oninput={on_key_input}
                        />
                    </div>
                </div>

                <div class="modal-footer">
                    <button class="btn-secondary" onclick={on_close}>{"Cancel"}</button>
                    <button id="btn-submit-connect" class="btn-primary" onclick={on_connect}>{"Establish P2P Channel"}</button>
                </div>
            </div>
        </div>
    }
}
