mod app;
mod components;
mod crypto;
mod state;
mod webrtc;

use app::App;

fn main() {
    yew::Renderer::<App>::new().render();
}
