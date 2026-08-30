use web_sys::HtmlInputElement;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct AuthScreenProps {
    pub on_create_identity: Callback<(String, Option<String>)>,
    pub on_import_identity: Callback<(String, String, Option<String>)>,
    pub on_quick_session: Callback<()>,
}

#[derive(Clone, Copy, PartialEq)]
enum AuthTab {
    Create,
    Import,
}

#[function_component(AuthScreen)]
pub fn auth_screen(props: &AuthScreenProps) -> Html {
    let current_tab = use_state(|| AuthTab::Create);
    let username_state = use_state(String::new);
    let pin_state = use_state(String::new);
    let seed_state = use_state(String::new);
    let error_state = use_state(|| Option::<String>::None);

    let set_create_tab = {
        let tab = current_tab.clone();
        let err = error_state.clone();
        Callback::from(move |_| {
            tab.set(AuthTab::Create);
            err.set(None);
        })
    };

    let set_import_tab = {
        let tab = current_tab.clone();
        let err = error_state.clone();
        Callback::from(move |_| {
            tab.set(AuthTab::Import);
            err.set(None);
        })
    };

    let on_username_change = {
        let state = username_state.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlInputElement = e.target_unchecked_into();
            state.set(target.value());
        })
    };

    let on_pin_change = {
        let state = pin_state.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlInputElement = e.target_unchecked_into();
            state.set(target.value());
        })
    };

    let on_seed_change = {
        let state = seed_state.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlInputElement = e.target_unchecked_into();
            state.set(target.value());
        })
    };

    let on_submit_create = {
        let username_val = username_state.clone();
        let pin_val = pin_state.clone();
        let err = error_state.clone();
        let on_create = props.on_create_identity.clone();

        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            let username = (*username_val).trim().to_string();
            if username.is_empty() {
                err.set(Some("Please enter a display name or handle".to_string()));
                return;
            }

            let pin = (*pin_val).trim().to_string();
            let pin_opt = if pin.is_empty() { None } else { Some(pin) };

            on_create.emit((username, pin_opt));
        })
    };

    let on_submit_import = {
        let username_val = username_state.clone();
        let seed_val = seed_state.clone();
        let pin_val = pin_state.clone();
        let err = error_state.clone();
        let on_import = props.on_import_identity.clone();

        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            let username = (*username_val).trim().to_string();
            if username.is_empty() {
                err.set(Some("Please enter your display name".to_string()));
                return;
            }

            let seed = (*seed_val).trim().to_string();
            if seed.len() != 64 {
                err.set(Some("Private seed must be a 64-character hex string (32 bytes)".to_string()));
                return;
            }

            let pin = (*pin_val).trim().to_string();
            let pin_opt = if pin.is_empty() { None } else { Some(pin) };

            on_import.emit((username, seed, pin_opt));
        })
    };

    let on_quick = {
        let cb = props.on_quick_session.clone();
        Callback::from(move |_| cb.emit(()))
    };

    html! {
        <div class="auth-page-container">
            <div class="auth-card">
                <div class="auth-header">
                    <div class="brand-logo" style="width: 40px; height: 40px; margin: 0 auto 12px;">
                        <svg viewBox="0 0 24 24">
                            <path d="M12 2L2 7l10 5 10-5-10-5zM2 17l10 5 10-5M2 12l10 5 10-5"/>
                        </svg>
                    </div>
                    <h2 class="auth-title">{"NebulaSync"}</h2>
                    <p class="auth-subtitle">{"Zero-Knowledge P2P Encrypted Communications"}</p>
                </div>

                <div class="auth-tabs">
                    <button 
                        class={classes!("auth-tab-btn", (*current_tab == AuthTab::Create).then_some("active"))}
                        onclick={set_create_tab}
                    >
                        {"Create Identity"}
                    </button>
                    <button 
                        class={classes!("auth-tab-btn", (*current_tab == AuthTab::Import).then_some("active"))}
                        onclick={set_import_tab}
                    >
                        {"Import Key"}
                    </button>
                </div>

                {
                    if let Some(ref err_msg) = *error_state {
                        html! {
                            <div class="auth-error-badge">
                                {err_msg}
                            </div>
                        }
                    } else {
                        html! {}
                    }
                }

                {
                    match *current_tab {
                        AuthTab::Create => html! {
                            <form onsubmit={on_submit_create} class="auth-form">
                                <div class="form-group">
                                    <label class="form-label">{"Display Name or Handle"}</label>
                                    <input 
                                        class="form-input"
                                        type="text"
                                        placeholder="e.g. Amitabh or Satoshi"
                                        value={(*username_state).clone()}
                                        oninput={on_username_change}
                                        autofocus=true
                                    />
                                </div>

                                <div class="form-group">
                                    <label class="form-label">
                                        {"Vault Unlock PIN / Passphrase "}
                                        <span style="color: var(--text-muted); font-size: 0.7rem;">{"(Optional)"}</span>
                                    </label>
                                    <input 
                                        class="form-input"
                                        type="password"
                                        placeholder="Enter PIN to encrypt your local vault"
                                        value={(*pin_state).clone()}
                                        oninput={on_pin_change}
                                    />
                                </div>

                                <button type="submit" class="btn-primary" style="width: 100%; justify-content: center; padding: 10px; margin-top: 6px;">
                                    {"Generate Cryptographic Identity & Enter"}
                                </button>
                            </form>
                        },
                        AuthTab::Import => html! {
                            <form onsubmit={on_submit_import} class="auth-form">
                                <div class="form-group">
                                    <label class="form-label">{"Display Name"}</label>
                                    <input 
                                        class="form-input"
                                        type="text"
                                        placeholder="Your handle"
                                        value={(*username_state).clone()}
                                        oninput={on_username_change}
                                    />
                                </div>

                                <div class="form-group">
                                    <label class="form-label">{"Private Seed / Secret Key (Hex)"}</label>
                                    <input 
                                        class="form-input"
                                        type="password"
                                        placeholder="64-character private seed"
                                        value={(*seed_state).clone()}
                                        oninput={on_seed_change}
                                    />
                                </div>

                                <div class="form-group">
                                    <label class="form-label">
                                        {"New Vault PIN "}
                                        <span style="color: var(--text-muted); font-size: 0.7rem;">{"(Optional)"}</span>
                                    </label>
                                    <input 
                                        class="form-input"
                                        type="password"
                                        placeholder="Set local unlock PIN"
                                        value={(*pin_state).clone()}
                                        oninput={on_pin_change}
                                    />
                                </div>

                                <button type="submit" class="btn-primary" style="width: 100%; justify-content: center; padding: 10px; margin-top: 6px;">
                                    {"Restore Cryptographic Identity"}
                                </button>
                            </form>
                        }
                    }
                }

                <div class="auth-divider">
                    <span>{"OR"}</span>
                </div>

                <button class="btn-secondary" onclick={on_quick} style="width: 100%; justify-content: center; font-size: 0.82rem;">
                    {"Instant Anonymous Guest Session"}
                </button>

                <div class="auth-security-footer">
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"></path>
                    </svg>
                    <span>{"Keys generated in-browser via X25519. Zero server storage."}</span>
                </div>
            </div>
        </div>
    }
}
