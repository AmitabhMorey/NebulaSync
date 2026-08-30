use yew::prelude::*;
use crate::state::{PeerItem, PeerStatus};

#[derive(Properties, PartialEq)]
pub struct SidebarProps {
    pub peers: Vec<PeerItem>,
    pub active_peer_id: Option<String>,
    pub on_select_peer: Callback<String>,
    pub on_open_connect: Callback<()>,
}

#[function_component(Sidebar)]
pub fn sidebar(props: &SidebarProps) -> Html {
    let on_connect = {
        let cb = props.on_open_connect.clone();
        Callback::from(move |_| cb.emit(()))
    };

    html! {
        <aside class="app-sidebar">
            <div class="sidebar-header">
                <span class="sidebar-title">{"Direct Peers"}</span>
                <button class="btn-icon" onclick={on_connect} title="Invite New Peer">
                    {"+"}
                </button>
            </div>

            <div class="peer-list">
                {
                    for props.peers.iter().map(|peer| {
                        let peer_id = peer.id.clone();
                        let is_active = props.active_peer_id.as_ref() == Some(&peer.id);
                        let on_click = {
                            let cb = props.on_select_peer.clone();
                            let pid = peer_id.clone();
                            Callback::from(move |_| cb.emit(pid.clone()))
                        };

                        let status_class = match peer.status {
                            PeerStatus::Online => "status-online",
                            PeerStatus::Away => "status-away",
                            PeerStatus::Busy => "status-busy",
                            PeerStatus::Offline => "status-offline",
                        };

                        let initial = peer.display_name.chars().next().unwrap_or('P').to_uppercase().to_string();

                        html! {
                            <div 
                                class={classes!("peer-card", is_active.then_some("active"))}
                                onclick={on_click}
                                key={peer.id.clone()}
                            >
                                <div class="peer-avatar">
                                    {initial}
                                    <span class={classes!("peer-status-indicator", status_class)}></span>
                                </div>
                                <div class="peer-info">
                                    <div class="peer-name">{&peer.display_name}</div>
                                    <div class="peer-preview">
                                        {if peer.is_connected { "E2EE Connected" } else { "Offline" }}
                                    </div>
                                </div>
                            </div>
                        }
                    })
                }
            </div>
        </aside>
    }
}
