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
                <button class="btn-icon" onclick={on_attach} title="Attach & Encrypt File" style="width: 32px; height: 32px;">
                    {"📎"}
                </button>

                <input
                    id="chat-message-input"
                    class="chat-input"
                    type="text"
                    placeholder="Type an end-to-end encrypted message... (Press Enter to send)"
                    value={(*input_value).clone()}
                    oninput={on_input}
                    onkeydown={on_keydown}
                />

                <button id="btn-send-message" class="btn-primary" onclick={on_send} style="padding: 8px 14px;">
                    <span>{"Send"}</span>
                    <span>{"➔"}</span>
                </button>
            </div>
        </div>
    }
}
