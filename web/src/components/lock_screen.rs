use web_sys::HtmlInputElement;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct LockScreenProps {
    pub username: String,
    pub on_unlock: Callback<String>,
    pub on_reset: Callback<()>,
}

#[function_component(LockScreen)]
pub fn lock_screen(props: &LockScreenProps) -> Html {
    let pin_value = use_state(String::new);
    let error_state = use_state(|| Option::<String>::None);

    let on_input = {
        let state = pin_value.clone();
        let err = error_state.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlInputElement = e.target_unchecked_into();
            state.set(target.value());
            err.set(None);
        })
    };

    let on_submit = {
        let pin = pin_value.clone();
        let err = error_state.clone();
        let on_unlock = props.on_unlock.clone();

        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            let p = (*pin).trim().to_string();
            if p.is_empty() {
                err.set(Some("Please enter your unlock PIN".to_string()));
                return;
            }
            on_unlock.emit(p);
        })
    };

    let on_reset_click = {
        let cb = props.on_reset.clone();
        Callback::from(move |_| cb.emit(()))
    };

    let initial = props.username.chars().next().unwrap_or('U').to_uppercase().to_string();

    html! {
        <div class="auth-page-container">
            <div class="auth-card" style="max-width: 380px;">
                <div class="auth-header">
                    <div class="peer-avatar" style="width: 56px; height: 56px; font-size: 1.3rem; margin: 0 auto 12px; background: #252b3d; border-color: rgba(79, 107, 254, 0.4);">
                        {initial}
                    </div>
                    <h2 class="auth-title">{&props.username}</h2>
                    <p class="auth-subtitle">{"Your cryptographic vault is locked"}</p>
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

                <form onsubmit={on_submit} class="auth-form">
                    <div class="form-group">
                        <label class="form-label">{"Enter Vault Unlock PIN"}</label>
                        <input 
                            class="form-input"
                            type="password"
                            placeholder="••••"
                            value={(*pin_value).clone()}
                            oninput={on_input}
                            autofocus=true
                        />
                    </div>

                    <button type="submit" class="btn-primary" style="width: 100%; justify-content: center; padding: 10px; margin-top: 6px;">
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <rect x="3" y="11" width="18" height="11" rx="2" ry="2"></rect>
                            <path d="M7 11V7a5 5 0 0 1 10 0v4"></path>
                        </svg>
                        <span>{"Unlock Session"}</span>
                    </button>
                </form>

                <div class="auth-divider">
                    <span>{"OR"}</span>
                </div>

                <button class="btn-secondary" onclick={on_reset_click} style="width: 100%; justify-content: center; font-size: 0.8rem;">
                    {"Switch Identity / Reset"}
                </button>
            </div>
        </div>
    }
}
