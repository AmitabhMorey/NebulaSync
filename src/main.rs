mod networking;
mod crypto;
mod messaging;
mod file_transfer;
mod presence;
mod ui;
mod utils;
mod auth;

use std::error::Error;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{info, error, warn};

use crate::auth::session::MutualAuthenticator;
use crate::crypto::engine::CryptoEngine;
use crate::file_transfer::manager::FileTransferManager;
use crate::messaging::handler::{SecureMessageHandler, MessageRouter};
use crate::messaging::types::{PeerId, MessageType};
use crate::presence::types::PresenceStatus;
use crate::networking::connection::TcpConnectionManager;
use crate::networking::discovery::MdnsDiscovery;
use crate::presence::manager::PresenceManager;
use crate::ui::cli::{CliInterface, CliCommand};
use crate::utils::config::Config;
use crate::utils::logging::{init_logging, LoggingConfig};

pub struct SecureChatApp {
    config: Config,
    cli: CliInterface,
    crypto_engine: CryptoEngine,
    connection_manager: TcpConnectionManager,
    discovery: MdnsDiscovery,
    message_router: MessageRouter,
    file_transfer_manager: FileTransferManager,
    presence_manager: PresenceManager,
    authenticator: MutualAuthenticator,
    own_peer_id: PeerId,
}

impl SecureChatApp {
    pub async fn new(config: Config) -> Result<Self, Box<dyn Error>> {
        // Initialize logging
        let logging_config = LoggingConfig {
            level: match config.log_level.as_str() {
                "trace" => tracing::Level::TRACE,
                "debug" => tracing::Level::DEBUG,
                "info" => tracing::Level::INFO,
                "warn" => tracing::Level::WARN,
                "error" => tracing::Level::ERROR,
                _ => tracing::Level::INFO,
            },
            log_file_path: "secure-rust-chat.log".to_string(),
            ..Default::default()
        };
        init_logging(logging_config)?;
        
        info!("Initializing SecureRustChat application");
        
        // Create peer ID from username
        let own_peer_id = PeerId::new(config.username.clone());
        
        // Initialize components
        let crypto_engine = CryptoEngine::new()?;
        let bind_addr: SocketAddr = format!("0.0.0.0:{}", config.chat_port).parse()?;
        let connection_manager = TcpConnectionManager::new(bind_addr).await?;
        let discovery = MdnsDiscovery::new()?;
        let message_router = MessageRouter::new();
        let file_transfer_manager = FileTransferManager::new(
            config.max_file_size_mb * 1024 * 1024, // Convert MB to bytes
            64 * 1024, // 64KB chunks
        ).0; // Take only the manager, not the channels
        let presence_manager = PresenceManager::new(own_peer_id.clone()).0; // Take only the manager
        let authenticator = MutualAuthenticator::new();
        
        let mut cli = CliInterface::new();
        cli.set_current_user(config.username.clone());
        
        Ok(Self {
            config,
            cli,
            crypto_engine,
            connection_manager,
            discovery,
            message_router,
            file_transfer_manager,
            presence_manager,
            authenticator,
            own_peer_id,
        })
    }
    
    pub async fn run(&mut self) -> Result<(), Box<dyn Error>> {
        info!("Starting SecureRustChat application");
        
        // Display welcome message
        self.cli.display_welcome();
        
        // Start main application loop
        loop {
            match self.cli.read_command().await {
                Ok(input) => {
                    if let Err(e) = self.handle_command(&input).await {
                        self.cli.display_error(&format!("Command failed: {}", e));
                    }
                }
                Err(e) => {
                    error!("Failed to read command: {}", e);
                    break;
                }
            }
        }
        
        info!("SecureRustChat application shutting down");
        Ok(())
    }
    
    async fn handle_command(&mut self, input: &str) -> Result<(), Box<dyn Error>> {
        let command = self.cli.parse_command(input)?;
        
        match command {
            CliCommand::Help => {
                self.cli.display_help();
            }
            CliCommand::SetUser(username) => {
                self.config.username = username.clone();
                self.own_peer_id = PeerId::new(username.clone());
                self.cli.set_current_user(username);
                self.cli.display_success("Username updated");
            }
            CliCommand::SetStatus(status) => {
                self.presence_manager.set_own_status(status.clone());
                self.cli.display_success(&format!("Status set to {}", status));
            }
            CliCommand::ListPeers => {
                self.cli.display_peers();
            }
            CliCommand::SendMessage { peer, message } => {
                self.send_message_to_peer(peer, message).await?;
            }
            CliCommand::SendFile { peer, path } => {
                self.send_file_to_peer(peer, path).await?;
            }
            CliCommand::ListTransfers => {
                self.cli.display_transfers();
            }
            CliCommand::CancelTransfer(transfer_id) => {
                self.file_transfer_manager.cancel_transfer(&transfer_id)?;
                self.cli.remove_transfer(&transfer_id);
                self.cli.display_success("Transfer cancelled");
            }
            CliCommand::Clear => {
                self.cli.clear_screen();
            }
            CliCommand::Quit => {
                self.cli.display_info("Goodbye!");
                std::process::exit(0);
            }
            CliCommand::Message(msg) => {
                self.cli.display_info(&format!("Direct message: {}", msg));
            }
        }
        
        Ok(())
    }
    
    async fn send_message_to_peer(&mut self, peer_id: PeerId, content: String) -> Result<(), Box<dyn Error>> {
        // For now, we'll skip the peer connection check
        // In a full implementation, this would check the connection manager
        
        let message_type = MessageType::Text {
            content: content.clone(),
            timestamp: std::time::SystemTime::now(),
        };
        
        // Route message through message router
        self.message_router.route_message(
            self.own_peer_id.clone(),
            peer_id.clone(),
            message_type,
        ).await?;
        
        self.cli.display_success(&format!("Message sent to {}", peer_id.0));
        info!("Message sent to peer: {}", peer_id.0);
        
        Ok(())
    }
    
    async fn send_file_to_peer(&mut self, peer_id: PeerId, file_path: PathBuf) -> Result<(), Box<dyn Error>> {
        // For now, we'll skip the peer connection check
        // In a full implementation, this would check the connection manager
        
        // Check if file exists
        if !file_path.exists() {
            return Err("File not found".into());
        }
        
        let transfer_id = self.file_transfer_manager.send_file(peer_id.clone(), &file_path).await?;
        
        let filename = file_path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        
        self.cli.update_transfer_progress(transfer_id, filename.clone(), 0.0);
        self.cli.display_success(&format!("File transfer started: {} to {}", filename, peer_id.0));
        info!("File transfer started: {} to peer {}", filename, peer_id.0);
        
        Ok(())
    }
    
    pub async fn start_background_tasks(&mut self) -> Result<(), Box<dyn Error>> {
        info!("Starting background tasks");
        
        // Start presence heartbeat loop
        tokio::spawn(async move {
            // This would normally start the presence manager heartbeat loop
            // For now, we'll just log that it's started
            info!("Presence heartbeat task started");
        });
        
        // Start peer discovery
        tokio::spawn(async move {
            info!("Peer discovery task started");
        });
        
        // Start connection management
        tokio::spawn(async move {
            info!("Connection management task started");
        });
        
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // Load configuration
    let config = Config::load_from_file("config.toml")
        .unwrap_or_else(|_| {
            println!("No config file found, using defaults");
            Config::default()
        });
    
    // Validate configuration
    if let Err(e) = config.validate() {
        eprintln!("Configuration error: {}", e);
        std::process::exit(1);
    }
    
    // Create and run application
    let mut app = SecureChatApp::new(config).await?;
    
    // Start background tasks
    app.start_background_tasks().await?;
    
    // Run main application loop
    app.run().await?;
    
    Ok(())
}