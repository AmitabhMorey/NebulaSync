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
                                    <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
                                        <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"></path>
                                    </svg>
                                    <span>{"AES-256-GCM"}</span>
                                    {
                                        if let Some(ref sas) = peer.sas_code {
                                            html! { <span class="profile-key-tag" style="color: #6ee7b7;">{format!("#{}" , sas)}</span> }
                                        } else {
                                            html! {}
                                        }
                                    }
                                </div>
                            </div>

                            <div class="messages-container" id="messages-stream">
                                <div class="encryption-notice">
                                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                        <rect x="3" y="11" width="18" height="11" rx="2" ry="2"></rect>
                                        <path d="M7 11V7a5 5 0 0 1 10 0v4"></path>
                                    </svg>
                                    <span>{"End-to-End Encrypted session via X25519 ECDH. Traffic is zero-knowledge."}</span>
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
                                                    <span class="e2ee-check">{"✓ E2EE"}</span>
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
                            <p>{"Select or connect with a peer to start messaging"}</p>
                        </div>
                    }
                }
            }
        </section>
    }
}
