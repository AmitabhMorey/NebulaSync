use std::collections::HashMap;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::SystemTime;
use tokio::io::{AsyncBufReadExt, BufReader};
use uuid::Uuid;

use crate::messaging::types::PeerId;
use crate::presence::types::PresenceStatus;
use crate::file_transfer::types::TransferStatus;
use crate::utils::errors::AppError;

pub struct CliInterface {
    current_user: Option<String>,
    connected_peers: HashMap<PeerId, PresenceStatus>,
    active_transfers: HashMap<Uuid, (String, f64)>, // transfer_id -> (filename, progress)
    command_history: Vec<String>,
    show_timestamps: bool,
}

impl CliInterface {
    pub fn new() -> Self {
        Self {
            current_user: None,
            connected_peers: HashMap::new(),
            active_transfers: HashMap::new(),
            command_history: Vec::new(),
            show_timestamps: true,
        }
    }
    
    pub fn set_current_user(&mut self, username: String) {
        self.current_user = Some(username);
    }
    
    pub fn update_peer_status(&mut self, peer_id: PeerId, status: PresenceStatus) {
        self.connected_peers.insert(peer_id, status);
    }
    
    pub fn remove_peer(&mut self, peer_id: &PeerId) {
        self.connected_peers.remove(peer_id);
    }
    
    pub fn update_transfer_progress(&mut self, transfer_id: Uuid, filename: String, progress: f64) {
        self.active_transfers.insert(transfer_id, (filename, progress));
    }
    
    pub fn remove_transfer(&mut self, transfer_id: &Uuid) {
        self.active_transfers.remove(transfer_id);
    }
    
    pub fn display_welcome(&self) {
        println!("╔══════════════════════════════════════════════════════════════╗");
        println!("║                    SecureRustChat v1.0                      ║");
        println!("║              Secure P2P Chat Application                    ║");
        println!("╚══════════════════════════════════════════════════════════════╝");
        println!();
        
        if let Some(username) = &self.current_user {
            println!("Welcome, {}!", username);
        } else {
            println!("Welcome! Please set your username with: /user <username>");
        }
        
        println!("Type /help for available commands");
        println!();
    }
    
    pub fn display_help(&self) {
        println!("Available Commands:");
        println!("  /help                    - Show this help message");
        println!("  /user <username>         - Set your username");
        println!("  /status <status>         - Set your status (online/away/busy)");
        println!("  /peers                   - List connected peers");
        println!("  /msg <peer> <message>    - Send a message to a peer");
        println!("  /file <peer> <path>      - Send a file to a peer");
        println!("  /transfers               - Show active file transfers");
        println!("  /cancel <transfer_id>    - Cancel a file transfer");
        println!("  /clear                   - Clear the screen");
        println!("  /quit                    - Exit the application");
        println!();
    }
    
    pub fn display_peers(&self) {
        if self.connected_peers.is_empty() {
            println!("No peers connected.");
            return;
        }
        
        println!("Connected Peers:");
        println!("┌─────────────────────────────────┬──────────────┐");
        println!("│ Peer ID                         │ Status       │");
        println!("├─────────────────────────────────┼──────────────┤");
        
        for (peer_id, status) in &self.connected_peers {
            let status_icon = match status {
                PresenceStatus::Online => "🟢",
                PresenceStatus::Away => "🟡",
                PresenceStatus::Busy => "🔴",
                PresenceStatus::Offline => "⚫",
            };
            
            println!("│ {:<31} │ {} {:<9} │", 
                     peer_id.0.chars().take(31).collect::<String>(),
                     status_icon,
                     status.to_string());
        }
        
        println!("└─────────────────────────────────┴──────────────┘");
        println!();
    }
    
    pub fn display_transfers(&self) {
        if self.active_transfers.is_empty() {
            println!("No active file transfers.");
            return;
        }
        
        println!("Active File Transfers:");
        println!("┌──────────────────────────────────────┬─────────────────────────┬──────────┐");
        println!("│ Transfer ID                          │ Filename                │ Progress │");
        println!("├──────────────────────────────────────┼─────────────────────────┼──────────┤");
        
        for (transfer_id, (filename, progress)) in &self.active_transfers {
            let progress_bar = self.create_progress_bar(*progress);
            println!("│ {:<36} │ {:<23} │ {:>7.1}% │", 
                     transfer_id.to_string().chars().take(36).collect::<String>(),
                     filename.chars().take(23).collect::<String>(),
                     progress);
            println!("│                                      │ {}                │          │", progress_bar);
        }
        
        println!("└──────────────────────────────────────┴─────────────────────────┴──────────┘");
        println!();
    }
    
    fn create_progress_bar(&self, progress: f64) -> String {
        let width = 23;
        let filled = ((progress / 100.0) * width as f64) as usize;
        let empty = width - filled;
        
        format!("[{}{}]", 
                "█".repeat(filled),
                "░".repeat(empty))
    }
    
    pub fn display_message(&self, sender: &PeerId, content: &str, timestamp: SystemTime) {
        let time_str = if self.show_timestamps {
            match timestamp.duration_since(SystemTime::UNIX_EPOCH) {
                Ok(duration) => {
                    let secs = duration.as_secs();
                    let hours = (secs / 3600) % 24;
                    let minutes = (secs / 60) % 60;
                    let seconds = secs % 60;
                    format!("[{:02}:{:02}:{:02}] ", hours, minutes, seconds)
                }
                Err(_) => "[??:??:??] ".to_string(),
            }
        } else {
            String::new()
        };
        
        println!("{}📨 {}: {}", time_str, sender.0, content);
    }
    
    pub fn display_file_transfer_notification(&self, sender: &PeerId, filename: &str, size: u64) {
        println!("📁 {} wants to send you a file: {} ({} bytes)", sender.0, filename, size);
        println!("   Use /accept or /decline to respond");
    }
    
    pub fn display_status_change(&self, peer_id: &PeerId, old_status: &PresenceStatus, new_status: &PresenceStatus) {
        let status_icon = match new_status {
            PresenceStatus::Online => "🟢",
            PresenceStatus::Away => "🟡",
            PresenceStatus::Busy => "🔴",
            PresenceStatus::Offline => "⚫",
        };
        
        println!("{} {} changed status from {} to {}", 
                 status_icon, peer_id.0, old_status, new_status);
    }
    
    pub fn display_error(&self, error: &str) {
        println!("❌ Error: {}", error);
    }
    
    pub fn display_success(&self, message: &str) {
        println!("✅ {}", message);
    }
    
    pub fn display_info(&self, message: &str) {
        println!("ℹ️  {}", message);
    }
    
    pub fn clear_screen(&self) {
        print!("\x1B[2J\x1B[1;1H");
        io::stdout().flush().unwrap();
    }
    
    pub fn get_prompt(&self) -> String {
        if let Some(username) = &self.current_user {
            format!("{}> ", username)
        } else {
            "guest> ".to_string()
        }
    }
    
    pub async fn read_command(&mut self) -> Result<String, AppError> {
        print!("{}", self.get_prompt());
        io::stdout().flush().unwrap();
        
        let stdin = tokio::io::stdin();
        let mut reader = BufReader::new(stdin);
        let mut line = String::new();
        
        reader.read_line(&mut line).await
            .map_err(|e| crate::utils::errors::NetworkError::ReceiveFailed(format!("Failed to read input: {}", e)))?;
        
        let command = line.trim().to_string();
        if !command.is_empty() {
            self.command_history.push(command.clone());
        }
        
        Ok(command)
    }
    
    pub fn parse_command(&self, input: &str) -> Result<CliCommand, AppError> {
        let parts: Vec<&str> = input.splitn(3, ' ').collect();
        
        if parts.is_empty() || !parts[0].starts_with('/') {
            return Ok(CliCommand::Message(input.to_string()));
        }
        
        match parts[0] {
            "/help" => Ok(CliCommand::Help),
            "/user" => {
                if parts.len() < 2 {
                    return Err(crate::utils::errors::NetworkError::InvalidAddress("Usage: /user <username>".to_string()).into());
                }
                Ok(CliCommand::SetUser(parts[1].to_string()))
            }
            "/status" => {
                if parts.len() < 2 {
                    return Err(crate::utils::errors::NetworkError::InvalidAddress("Usage: /status <online|away|busy>".to_string()).into());
                }
                let status = match parts[1].to_lowercase().as_str() {
                    "online" => PresenceStatus::Online,
                    "away" => PresenceStatus::Away,
                    "busy" => PresenceStatus::Busy,
                    _ => return Err(crate::utils::errors::NetworkError::InvalidAddress("Invalid status. Use: online, away, or busy".to_string()).into()),
                };
                Ok(CliCommand::SetStatus(status))
            }
            "/peers" => Ok(CliCommand::ListPeers),
            "/msg" => {
                if parts.len() < 3 {
                    return Err(crate::utils::errors::NetworkError::InvalidAddress("Usage: /msg <peer> <message>".to_string()).into());
                }
                Ok(CliCommand::SendMessage {
                    peer: PeerId::new(parts[1].to_string()),
                    message: parts[2].to_string(),
                })
            }
            "/file" => {
                if parts.len() < 3 {
                    return Err(crate::utils::errors::NetworkError::InvalidAddress("Usage: /file <peer> <path>".to_string()).into());
                }
                Ok(CliCommand::SendFile {
                    peer: PeerId::new(parts[1].to_string()),
                    path: PathBuf::from(parts[2]),
                })
            }
            "/transfers" => Ok(CliCommand::ListTransfers),
            "/cancel" => {
                if parts.len() < 2 {
                    return Err(crate::utils::errors::NetworkError::InvalidAddress("Usage: /cancel <transfer_id>".to_string()).into());
                }
                let transfer_id = parts[1].parse::<Uuid>()
                    .map_err(|_| crate::utils::errors::NetworkError::InvalidAddress("Invalid transfer ID".to_string()))?;
                Ok(CliCommand::CancelTransfer(transfer_id))
            }
            "/clear" => Ok(CliCommand::Clear),
            "/quit" => Ok(CliCommand::Quit),
            _ => Err(crate::utils::errors::NetworkError::InvalidAddress(format!("Unknown command: {}. Type /help for available commands.", parts[0])).into()),
        }
    }
    
    pub fn toggle_timestamps(&mut self) {
        self.show_timestamps = !self.show_timestamps;
        let status = if self.show_timestamps { "enabled" } else { "disabled" };
        self.display_info(&format!("Timestamps {}", status));
    }
    
    pub fn get_command_history(&self) -> &[String] {
        &self.command_history
    }
}

#[derive(Debug, Clone)]
pub enum CliCommand {
    Help,
    SetUser(String),
    SetStatus(PresenceStatus),
    ListPeers,
    SendMessage { peer: PeerId, message: String },
    SendFile { peer: PeerId, path: PathBuf },
    ListTransfers,
    CancelTransfer(Uuid),
    Clear,
    Quit,
    Message(String), // For direct messages without /msg prefix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_interface_creation() {
        let cli = CliInterface::new();
        assert!(cli.current_user.is_none());
        assert!(cli.connected_peers.is_empty());
        assert!(cli.active_transfers.is_empty());
        assert!(cli.show_timestamps);
    }

    #[test]
    fn test_set_current_user() {
        let mut cli = CliInterface::new();
        cli.set_current_user("testuser".to_string());
        assert_eq!(cli.current_user, Some("testuser".to_string()));
    }

    #[test]
    fn test_peer_management() {
        let mut cli = CliInterface::new();
        let peer_id = PeerId::new("test_peer".to_string());
        
        cli.update_peer_status(peer_id.clone(), PresenceStatus::Online);
        assert_eq!(cli.connected_peers.get(&peer_id), Some(&PresenceStatus::Online));
        
        cli.remove_peer(&peer_id);
        assert!(!cli.connected_peers.contains_key(&peer_id));
    }

    #[test]
    fn test_transfer_management() {
        let mut cli = CliInterface::new();
        let transfer_id = Uuid::new_v4();
        
        cli.update_transfer_progress(transfer_id, "test.txt".to_string(), 50.0);
        assert!(cli.active_transfers.contains_key(&transfer_id));
        
        cli.remove_transfer(&transfer_id);
        assert!(!cli.active_transfers.contains_key(&transfer_id));
    }

    #[test]
    fn test_command_parsing() {
        let cli = CliInterface::new();
        
        // Test help command
        let cmd = cli.parse_command("/help").unwrap();
        assert!(matches!(cmd, CliCommand::Help));
        
        // Test user command
        let cmd = cli.parse_command("/user testuser").unwrap();
        assert!(matches!(cmd, CliCommand::SetUser(ref name) if name == "testuser"));
        
        // Test status command
        let cmd = cli.parse_command("/status online").unwrap();
        assert!(matches!(cmd, CliCommand::SetStatus(PresenceStatus::Online)));
        
        // Test message command
        let cmd = cli.parse_command("/msg peer1 hello world").unwrap();
        assert!(matches!(cmd, CliCommand::SendMessage { ref peer, ref message } 
                if peer.0 == "peer1" && message == "hello world"));
        
        // Test file command
        let cmd = cli.parse_command("/file peer1 /path/to/file.txt").unwrap();
        assert!(matches!(cmd, CliCommand::SendFile { ref peer, ref path } 
                if peer.0 == "peer1" && path == &PathBuf::from("/path/to/file.txt")));
        
        // Test quit command
        let cmd = cli.parse_command("/quit").unwrap();
        assert!(matches!(cmd, CliCommand::Quit));
    }

    #[test]
    fn test_invalid_commands() {
        let cli = CliInterface::new();
        
        // Test invalid command
        let result = cli.parse_command("/invalid");
        assert!(result.is_err());
        
        // Test incomplete user command
        let result = cli.parse_command("/user");
        assert!(result.is_err());
        
        // Test invalid status
        let result = cli.parse_command("/status invalid");
        assert!(result.is_err());
        
        // Test incomplete message command
        let result = cli.parse_command("/msg peer1");
        assert!(result.is_err());
    }

    #[test]
    fn test_progress_bar_creation() {
        let cli = CliInterface::new();
        
        let bar_0 = cli.create_progress_bar(0.0);
        assert!(bar_0.starts_with('[') && bar_0.ends_with(']'));
        assert!(bar_0.contains('░'));
        
        let bar_50 = cli.create_progress_bar(50.0);
        assert!(bar_50.contains('█') && bar_50.contains('░'));
        
        let bar_100 = cli.create_progress_bar(100.0);
        assert!(bar_100.contains('█'));
        assert!(!bar_100.contains('░'));
    }

    #[test]
    fn test_prompt_generation() {
        let mut cli = CliInterface::new();
        
        // Test guest prompt
        assert_eq!(cli.get_prompt(), "guest> ");
        
        // Test user prompt
        cli.set_current_user("testuser".to_string());
        assert_eq!(cli.get_prompt(), "testuser> ");
    }

    #[test]
    fn test_toggle_timestamps() {
        let mut cli = CliInterface::new();
        
        assert!(cli.show_timestamps);
        cli.toggle_timestamps();
        assert!(!cli.show_timestamps);
        cli.toggle_timestamps();
        assert!(cli.show_timestamps);
    }

    #[test]
    fn test_command_history() {
        let mut cli = CliInterface::new();
        
        assert!(cli.get_command_history().is_empty());
        
        // Command history is updated in read_command, so we'll test the storage directly
        cli.command_history.push("test command".to_string());
        assert_eq!(cli.get_command_history().len(), 1);
        assert_eq!(cli.get_command_history()[0], "test command");
    }
}