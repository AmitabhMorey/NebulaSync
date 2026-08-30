use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct HeaderProps {
    pub username: String,
    pub peer_id: String,
    pub on_open_connect: Callback<()>,
    pub on_open_keys: Callback<()>,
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
                <span class="brand-badge">{"WASM E2EE"}</span>
            </div>

            <div class="header-actions">
                <div class="profile-card">
                    <span class="status-dot"></span>
                    <span class="profile-name">{&props.username}</span>
                    <span class="profile-key-tag">{format!("({})", &props.peer_id)}</span>
                </div>

                <button id="btn-security-keys" class="btn-secondary" onclick={on_keys} title="View Cryptographic Keys & Verification">
                    <span>{"🔐 Keys & SAS"}</span>
                </button>

                <button id="btn-connect-peer" class="btn-primary" onclick={on_connect}>
                    <span>{"+ Connect Peer"}</span>
                </button>
            </div>
        </header>
    }
}
