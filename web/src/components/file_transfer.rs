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
        <div style="padding: 0 24px 12px; display: flex; flex-direction: column; gap: 8px;">
            {
                for props.transfers.iter().map(|tx| {
                    let progress_pct = (tx.progress * 100.0) as u32;
                    let status_text = match tx.status {
                        TransferStatus::Pending => "Encrypting...",
                        TransferStatus::Transferring => "Streaming P2P Chunks...",
                        TransferStatus::Completed => "Complete (Verified SHA-256)",
                        TransferStatus::Failed => "Transfer Failed",
                    };

                    html! {
                        <div class="file-card" key={tx.id.clone()}>
                            <div class="file-icon">{"📄"}</div>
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
