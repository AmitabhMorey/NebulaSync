use yew::prelude::*;
use crate::state::{FileTransferItem, TransferStatus};

#[derive(Properties, PartialEq)]
pub struct FileTransferProps {
    pub transfers: Vec<FileTransferItem>,
}

#[function_component(FileTransfer)]
pub fn file_transfer(props: &FileTransferProps) -> Html {
    if props.transfers.is_empty() {
        return html! {};
    }

    html! {
        <div style="padding: 0 20px 10px; display: flex; flex-direction: column; gap: 8px;">
            {
                for props.transfers.iter().map(|tx| {
                    let progress_pct = (tx.progress * 100.0) as u32;
                    let status_text = match tx.status {
                        TransferStatus::Pending => "Encrypting payload...",
                        TransferStatus::Transferring => "Streaming P2P chunks...",
                        TransferStatus::Completed => "Completed (SHA-256 verified)",
                        TransferStatus::Failed => "Transfer failed",
                    };

                    html! {
                        <div class="file-card" key={tx.id.clone()}>
                            <div class="file-icon">
                                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                                    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"></path>
                                    <polyline points="14 2 14 8 20 8"></polyline>
                                </svg>
                            </div>
                            <div class="file-details">
                                <div class="file-name">{&tx.filename}</div>
                                <div class="file-size">{format!("{} • {}", &tx.size_formatted, status_text)}</div>
                                <div class="progress-bar-container">
                                    <div class="progress-bar-fill" style={format!("width: {}%;", progress_pct)}></div>
                                </div>
                            </div>
                        </div>
                    }
                })
            }
        </div>
    }
}
