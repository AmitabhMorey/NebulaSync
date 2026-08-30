use yew::prelude::*;
use crate::state::{ChatMessage, PeerItem};

#[derive(Properties, PartialEq)]
pub struct ChatWindowProps {
    pub peer: Option<PeerItem>,
    pub messages: Vec<ChatMessage>,
    pub on_open_keys: Callback<()>,
}

#[function_component(ChatWindow)]
pub fn chat_window(props: &ChatWindowProps) -> Html {
    let on_keys = {
        let cb = props.on_open_keys.clone();
        Callback::from(move |_| cb.emit(()))
    };

    html! {
        <section class="chat-area">
            {
                if let Some(ref peer) = props.peer {
                    html! {
                        <>
                            <div class="chat-header">
                                <div class="chat-header-info">
                                    <div class="chat-header-name">{&peer.display_name}</div>
                                </div>
                                <div class="security-badge" onclick={on_keys}>
                                    <span>{"🔒"}</span>
                                    <span>{"AES-256-GCM Verified"}</span>
                                    {
                                        if let Some(ref sas) = peer.sas_code {
                                            html! { <span class="profile-key-tag">{format!("SAS: #{}", sas)}</span> }
                                        } else {
                                            html! {}
                                        }
                                    }
                                </div>
                            </div>

                            <div class="messages-container" id="messages-stream">
                                <div class="encryption-notice">
                                    <span>{"🛡️"}</span>
                                    <span>{"End-to-End Encrypted via WebAssembly X25519 ECDH. No intermediary can read your messages."}</span>
                                </div>

                                {
                                    for props.messages.iter().map(|msg| {
                                        let wrapper_class = if msg.is_outgoing {
                                            "message-bubble-wrapper outgoing"
                                        } else {
                                            "message-bubble-wrapper incoming"
                                        };

                                        html! {
                                            <div class={wrapper_class} key={msg.id.clone()}>
                                                <span class="message-sender-name">
                                                    {if msg.is_outgoing { "You" } else { &peer.display_name }}
                                                </span>
                                                <div class="message-bubble">
                                                    {&msg.content}
                                                </div>
                                                <div class="message-footer">
                                                    <span>{&msg.timestamp}</span>
                                                    <span class="e2ee-check" title="Encrypted & Signed">{"✓ E2EE"}</span>
                                                </div>
                                            </div>
                                        }
                                    })
                                }
                            </div>
                        </>
                    }
                } else {
                    html! {
                        <div class="messages-container" style="align-items: center; justify-content: center; color: var(--text-muted);">
                            <p>{"Select or connect with a peer to begin secure messaging"}</p>
                        </div>
                    }
                }
            }
        </section>
    }
}
