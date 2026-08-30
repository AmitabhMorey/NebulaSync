use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct HeaderProps {
    pub username: String,
    pub peer_id: String,
    pub on_open_connect: Callback<()>,
    pub on_open_keys: Callback<()>,
    pub on_lock_session: Callback<()>,
}

#[function_component(Header)]
pub fn header(props: &HeaderProps) -> Html {
    let on_connect = {
        let cb = props.on_open_connect.clone();
        Callback::from(move |_| cb.emit(()))
    };

    let on_keys = {
        let cb = props.on_open_keys.clone();
        Callback::from(move |_| cb.emit(()))
    };

    let on_lock = {
        let cb = props.on_lock_session.clone();
        Callback::from(move |_| cb.emit(()))
    };

    html! {
        <header class="app-header">
            <div class="brand-section">
                <div class="brand-logo">
                    <svg viewBox="0 0 24 24">
                        <path d="M12 2L2 7l10 5 10-5-10-5zM2 17l10 5 10-5M2 12l10 5 10-5"/>
                    </svg>
                </div>
                <div>
                    <h1 class="brand-title">{"NebulaSync"}</h1>
                </div>
                <span class="brand-badge">{"E2EE"}</span>
            </div>

            <div class="header-actions">
                <div class="profile-card">
                    <span class="status-dot"></span>
                    <span class="profile-name">{&props.username}</span>
                    <span class="profile-key-tag">{format!("({})", &props.peer_id)}</span>
                </div>

                <button id="btn-security-keys" class="btn-secondary" onclick={on_keys} title="View Cryptographic Keys">
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <rect x="3" y="11" width="18" height="11" rx="2" ry="2"></rect>
                        <path d="M7 11V7a5 5 0 0 1 10 0v4"></path>
                    </svg>
                    <span>{"Keys & SAS"}</span>
                </button>

                <button id="btn-connect-peer" class="btn-primary" onclick={on_connect}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <line x1="12" y1="5" x2="12" y2="19"></line>
                        <line x1="5" y1="12" x2="19" y2="12"></line>
                    </svg>
                    <span>{"Connect Peer"}</span>
                </button>

                <button id="btn-lock-session" class="btn-icon" onclick={on_lock} title="Lock Vault / Switch Identity">
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"></path>
                        <polyline points="16 17 21 12 16 7"></polyline>
                        <line x1="21" y1="12" x2="9" y2="12"></line>
                    </svg>
                </button>
            </div>
        </header>
    }
}
