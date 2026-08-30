use web_sys::HtmlInputElement;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct MessageInputProps {
    pub on_send_message: Callback<String>,
    pub on_attach_file: Callback<()>,
}

#[function_component(MessageInput)]
pub fn message_input(props: &MessageInputProps) -> Html {
    let input_value = use_state(String::new);

    let on_input = {
        let input_val = input_value.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlInputElement = e.target_unchecked_into();
            input_val.set(target.value());
        })
    };

    let on_send = {
        let input_val = input_value.clone();
        let on_send_cb = props.on_send_message.clone();
        Callback::from(move |_| {
            let text = (*input_val).trim().to_string();
            if !text.is_empty() {
                on_send_cb.emit(text);
                input_val.set(String::new());
            }
        })
    };

    let on_keydown = {
        let input_val = input_value.clone();
        let on_send_cb = props.on_send_message.clone();
        Callback::from(move |e: KeyboardEvent| {
            if e.key() == "Enter" && !e.shift_key() {
                e.prevent_default();
                let text = (*input_val).trim().to_string();
                if !text.is_empty() {
                    on_send_cb.emit(text);
                    input_val.set(String::new());
                }
            }
        })
    };

    let on_attach = {
        let cb = props.on_attach_file.clone();
        Callback::from(move |_| cb.emit(()))
    };

    html! {
        <div class="chat-input-area">
            <div class="input-box-wrapper">
                <button class="btn-icon" onclick={on_attach} title="Attach & Encrypt File" style="border: none;">
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"></path>
                    </svg>
                </button>

                <input
                    id="chat-message-input"
                    class="chat-input"
                    type="text"
                    placeholder="Type an encrypted message... (Press Enter to send)"
                    value={(*input_value).clone()}
                    oninput={on_input}
                    onkeydown={on_keydown}
                />

                <button id="btn-send-message" class="btn-primary" onclick={on_send}>
                    <span>{"Send"}</span>
                </button>
            </div>
        </div>
    }
}
