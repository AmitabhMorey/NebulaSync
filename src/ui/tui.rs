//! Terminal User Interface implementation using ratatui
//! 
//! This module provides a rich terminal interface for the secure chat application
//! with real-time message display, peer list, and file transfer progress.

#[cfg(feature = "tui")]
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};

#[cfg(feature = "tui")]
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};

use crate::messaging::types::{PeerId, MessageType};
use crate::presence::types::PresenceStatus;
use crate::utils::errors::AppError;
use std::collections::HashMap;
use std::io;
use std::time::SystemTime;
use uuid::Uuid;

/// Represents a chat message in the TUI
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub sender: PeerId,
    pub content: String,
    pub timestamp: SystemTime,
    pub message_type: MessageType,
}

/// Represents a peer in the peer list
#[derive(Debug, Clone)]
pub struct TuiPeer {
    pub id: PeerId,
    pub display_name: String,
    pub status: PresenceStatus,
    pub last_seen: SystemTime,
}

/// Represents a file transfer in progress
#[derive(Debug, Clone)]
pub struct FileTransferInfo {
    pub id: Uuid,
    pub filename: String,
    pub progress: f64,
    pub total_size: u64,
    pub peer_id: PeerId,
    pub is_upload: bool,
}

/// Application state for the TUI
#[derive(Debug)]
pub struct TuiState {
    pub messages: Vec<ChatMessage>,
    pub peers: HashMap<PeerId, TuiPeer>,
    pub file_transfers: HashMap<Uuid, FileTransferInfo>,
    pub current_input: String,
    pub selected_peer: Option<PeerId>,
    pub peer_list_state: ListState,
    pub show_help: bool,
    pub status_message: Option<String>,
}

impl Default for TuiState {
    fn default() -> Self {
        Self {
            messages: Vec::new(),
            peers: HashMap::new(),
            file_transfers: HashMap::new(),
            current_input: String::new(),
            selected_peer: None,
            peer_list_state: ListState::default(),
            show_help: false,
            status_message: None,
        }
    }
}

impl TuiState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_message(&mut self, message: ChatMessage) {
        self.messages.push(message);
        // Keep only the last 1000 messages to prevent memory issues
        if self.messages.len() > 1000 {
            self.messages.remove(0);
        }
    }

    pub fn update_peer(&mut self, peer: TuiPeer) {
        self.peers.insert(peer.id.clone(), peer);
    }

    pub fn remove_peer(&mut self, peer_id: &PeerId) {
        self.peers.remove(peer_id);
    }

    pub fn update_file_transfer(&mut self, transfer: FileTransferInfo) {
        self.file_transfers.insert(transfer.id, transfer);
    }

    pub fn remove_file_transfer(&mut self, transfer_id: &Uuid) {
        self.file_transfers.remove(transfer_id);
    }

    pub fn select_next_peer(&mut self) {
        let peer_count = self.peers.len();
        if peer_count == 0 {
            return;
        }

        let current = self.peer_list_state.selected().unwrap_or(0);
        let next = if current >= peer_count - 1 { 0 } else { current + 1 };
        self.peer_list_state.select(Some(next));
        
        // Update selected peer
        let peer_ids: Vec<_> = self.peers.keys().cloned().collect();
        if let Some(peer_id) = peer_ids.get(next) {
            self.selected_peer = Some(peer_id.clone());
        }
    }

    pub fn select_previous_peer(&mut self) {
        let peer_count = self.peers.len();
        if peer_count == 0 {
            return;
        }

        let current = self.peer_list_state.selected().unwrap_or(0);
        let previous = if current == 0 { peer_count - 1 } else { current - 1 };
        self.peer_list_state.select(Some(previous));
        
        // Update selected peer
        let peer_ids: Vec<_> = self.peers.keys().cloned().collect();
        if let Some(peer_id) = peer_ids.get(previous) {
            self.selected_peer = Some(peer_id.clone());
        }
    }
}

/// Terminal User Interface for the secure chat application
#[cfg(feature = "tui")]
pub struct TuiInterface {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
    state: TuiState,
}

#[cfg(feature = "tui")]
impl TuiInterface {
    pub fn new() -> Result<Self, AppError> {
        enable_raw_mode().map_err(|e| AppError::Io(e))?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)
            .map_err(|e| AppError::Io(e))?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)
            .map_err(|e| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

        Ok(Self {
            terminal,
            state: TuiState::new(),
        })
    }

    pub fn cleanup(&mut self) -> Result<(), AppError> {
        disable_raw_mode().map_err(|e| AppError::Io(e))?;
        execute!(
            self.terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        ).map_err(|e| AppError::Io(e))?;
        self.terminal.show_cursor()
            .map_err(|e| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))?;
        Ok(())
    }

    pub fn draw(&mut self) -> Result<(), AppError> {
        let state = &mut self.state;
        self.terminal.draw(|f| render_ui(f, state))
            .map_err(|e| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))?;
        Ok(())
    }

    pub fn handle_events(&mut self) -> Result<bool, AppError> {
        if event::poll(std::time::Duration::from_millis(50))
            .map_err(|e| AppError::Io(e))? {
            
            if let Event::Key(key) = event::read()
                .map_err(|e| AppError::Io(e))? {
                
                if key.kind == KeyEventKind::Press {
                    return self.handle_key_event(key.code);
                }
            }
        }
        Ok(false)
    }

    fn handle_key_event(&mut self, key: KeyCode) -> Result<bool, AppError> {
        match key {
            KeyCode::Char('q') if self.state.current_input.is_empty() => return Ok(true),
            KeyCode::F(1) => self.state.show_help = !self.state.show_help,
            KeyCode::Up => self.state.select_previous_peer(),
            KeyCode::Down => self.state.select_next_peer(),
            KeyCode::Enter => {
                if !self.state.current_input.is_empty() {
                    self.send_message();
                }
            },
            KeyCode::Backspace => {
                self.state.current_input.pop();
            },
            KeyCode::Char(c) => {
                self.state.current_input.push(c);
            },
            _ => {}
        }
        Ok(false)
    }

    fn send_message(&mut self) {
        if let Some(selected_peer) = self.state.selected_peer.clone() {
            let message = ChatMessage {
                sender: PeerId::new("You".to_string()),
                content: self.state.current_input.clone(),
                timestamp: SystemTime::now(),
                message_type: MessageType::Text {
                    content: self.state.current_input.clone(),
                    timestamp: SystemTime::now(),
                },
            };
            self.state.add_message(message);
            self.state.current_input.clear();
            self.state.status_message = Some(format!("Message sent to {}", selected_peer.as_str()));
        } else {
            self.state.status_message = Some("No peer selected".to_string());
        }
    }

    fn render_ui(&mut self, f: &mut Frame) {
        render_ui(f, &mut self.state);
    }
}

#[cfg(feature = "tui")]
fn render_ui(f: &mut Frame, state: &mut TuiState) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(75), Constraint::Percentage(25)])
            .split(f.size());

        let left_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(3), Constraint::Length(3), Constraint::Length(3)])
            .split(chunks[0]);

        // Render messages
        render_messages(f, left_chunks[0], state);
        
        // Render input box
        render_input(f, left_chunks[1], state);
        
        // Render status bar
        render_status(f, left_chunks[2], state);

        let right_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
            .split(chunks[1]);

        // Render peer list
        render_peers(f, right_chunks[0], state);
        
        // Render file transfers
        render_file_transfers(f, right_chunks[1], state);

        // Render help if needed
        if state.show_help {
            render_help(f);
        }
}

#[cfg(feature = "tui")]
fn render_messages(f: &mut Frame, area: Rect, state: &TuiState) {
    let messages: Vec<ListItem> = state.messages
            .iter()
            .map(|msg| {
                let timestamp = msg.timestamp
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let time_str = format!("{:02}:{:02}", (timestamp / 60) % 60, timestamp % 60);
                
                let content = Line::from(vec![
                    Span::styled(
                        format!("[{}] ", time_str),
                        Style::default().fg(Color::Gray),
                    ),
                    Span::styled(
                        format!("{}: ", msg.sender.as_str()),
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(&msg.content),
                ]);
                
                ListItem::new(content)
            })
            .collect();

        let messages_widget = List::new(messages)
            .block(Block::default().borders(Borders::ALL).title("Messages"))
            .style(Style::default().fg(Color::White));

        f.render_widget(messages_widget, area);
}

#[cfg(feature = "tui")]
fn render_input(f: &mut Frame, area: Rect, state: &TuiState) {
    let input = Paragraph::new(state.current_input.as_str())
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title("Input"));
        f.render_widget(input, area);
}

#[cfg(feature = "tui")]
fn render_status(f: &mut Frame, area: Rect, state: &TuiState) {
    let status_text = if let Some(ref msg) = state.status_message {
        msg.clone()
    } else if let Some(ref peer) = state.selected_peer {
        format!("Selected: {}", peer.as_str())
    } else {
        "No peer selected - Use ↑↓ to select, F1 for help, 'q' to quit".to_string()
    };

        let status = Paragraph::new(status_text)
            .style(Style::default().fg(Color::Green))
            .block(Block::default().borders(Borders::ALL).title("Status"));
        f.render_widget(status, area);
}

#[cfg(feature = "tui")]
fn render_peers(f: &mut Frame, area: Rect, state: &mut TuiState) {
    let peers: Vec<ListItem> = state.peers
            .values()
            .map(|peer| {
                let status_color = match peer.status {
                    PresenceStatus::Online => Color::Green,
                    PresenceStatus::Away => Color::Yellow,
                    PresenceStatus::Busy => Color::Red,
                    PresenceStatus::Offline => Color::Gray,
                };

                let content = Line::from(vec![
                    Span::styled("● ", Style::default().fg(status_color)),
                    Span::raw(&peer.display_name),
                ]);
                
                ListItem::new(content)
            })
            .collect();

        let peers_widget = List::new(peers)
            .block(Block::default().borders(Borders::ALL).title("Peers"))
            .style(Style::default().fg(Color::White))
            .highlight_style(Style::default().bg(Color::Blue).add_modifier(Modifier::BOLD));

        f.render_stateful_widget(peers_widget, area, &mut state.peer_list_state);
}

#[cfg(feature = "tui")]
fn render_file_transfers(f: &mut Frame, area: Rect, state: &TuiState) {
    let transfers: Vec<ListItem> = state.file_transfers
            .values()
            .map(|transfer| {
                let direction = if transfer.is_upload { "↑" } else { "↓" };
                let progress_bar = "█".repeat((transfer.progress * 20.0) as usize);
                let empty_bar = "░".repeat(20 - (transfer.progress * 20.0) as usize);
                
                let content = Line::from(vec![
                    Span::raw(format!("{} ", direction)),
                    Span::raw(&transfer.filename),
                    Span::raw(format!(" [{}{}] {:.1}%", progress_bar, empty_bar, transfer.progress * 100.0)),
                ]);
                
                ListItem::new(content)
            })
            .collect();

        let transfers_widget = List::new(transfers)
            .block(Block::default().borders(Borders::ALL).title("File Transfers"))
            .style(Style::default().fg(Color::White));

        f.render_widget(transfers_widget, area);
}

#[cfg(feature = "tui")]
fn render_help(f: &mut Frame) {
        let help_text = vec![
            "SecureRustChat - Help",
            "",
            "Navigation:",
            "  ↑/↓     - Select peer",
            "  Enter   - Send message",
            "  F1      - Toggle help",
            "  q       - Quit (when input is empty)",
            "",
            "Commands:",
            "  /help   - Show help",
            "  /peers  - List peers",
            "  /file   - Send file",
            "  /status - Change status",
            "",
            "Press F1 to close help",
        ];

        let help_lines: Vec<Line> = help_text
            .iter()
            .map(|&text| Line::from(text))
            .collect();

        let help_paragraph = Paragraph::new(help_lines)
            .block(Block::default().borders(Borders::ALL).title("Help"))
            .wrap(Wrap { trim: true })
            .style(Style::default().fg(Color::White).bg(Color::Black));

        let area = centered_rect(60, 70, f.size());
        f.render_widget(Clear, area);
        f.render_widget(help_paragraph, area);
}

impl TuiInterface {
    pub fn add_message(&mut self, sender: PeerId, content: String, message_type: MessageType) {
        let message = ChatMessage {
            sender,
            content,
            timestamp: SystemTime::now(),
            message_type,
        };
        self.state.add_message(message);
    }

    pub fn update_peer(&mut self, peer_id: PeerId, display_name: String, status: PresenceStatus) {
        let peer = TuiPeer {
            id: peer_id,
            display_name,
            status,
            last_seen: SystemTime::now(),
        };
        self.state.update_peer(peer);
    }

    pub fn remove_peer(&mut self, peer_id: &PeerId) {
        self.state.remove_peer(peer_id);
    }

    pub fn update_file_transfer(&mut self, id: Uuid, filename: String, progress: f64, total_size: u64, peer_id: PeerId, is_upload: bool) {
        let transfer = FileTransferInfo {
            id,
            filename,
            progress,
            total_size,
            peer_id,
            is_upload,
        };
        self.state.update_file_transfer(transfer);
    }

    pub fn set_status_message(&mut self, message: String) {
        self.state.status_message = Some(message);
    }
}

#[cfg(feature = "tui")]
fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

// Stub implementation for when TUI feature is not enabled
#[cfg(not(feature = "tui"))]
pub struct TuiInterface;

#[cfg(not(feature = "tui"))]
impl TuiInterface {
    pub fn new() -> Result<Self, AppError> {
        Err(AppError::Authentication("TUI feature not enabled".to_string()))
    }

    pub fn cleanup(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    pub fn draw(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    pub fn handle_events(&mut self) -> Result<bool, AppError> {
        Ok(false)
    }

    pub fn add_message(&mut self, _sender: PeerId, _content: String, _message_type: MessageType) {}
    pub fn update_peer(&mut self, _peer_id: PeerId, _display_name: String, _status: PresenceStatus) {}
    pub fn remove_peer(&mut self, _peer_id: &PeerId) {}
    pub fn update_file_transfer(&mut self, _id: Uuid, _filename: String, _progress: f64, _total_size: u64, _peer_id: PeerId, _is_upload: bool) {}
    pub fn set_status_message(&mut self, _message: String) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tui_state_creation() {
        let state = TuiState::new();
        assert!(state.messages.is_empty());
        assert!(state.peers.is_empty());
        assert!(state.file_transfers.is_empty());
        assert!(state.current_input.is_empty());
        assert!(state.selected_peer.is_none());
        assert!(!state.show_help);
    }

    #[test]
    fn test_add_message() {
        let mut state = TuiState::new();
        let message = ChatMessage {
            sender: PeerId::new("test".to_string()),
            content: "Hello".to_string(),
            timestamp: SystemTime::now(),
            message_type: MessageType::Text {
                content: "Hello".to_string(),
                timestamp: SystemTime::now(),
            },
        };
        
        state.add_message(message);
        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.messages[0].content, "Hello");
    }

    #[test]
    fn test_update_peer() {
        let mut state = TuiState::new();
        let peer_id = PeerId::new("test_peer".to_string());
        let peer = TuiPeer {
            id: peer_id.clone(),
            display_name: "Test Peer".to_string(),
            status: PresenceStatus::Online,
            last_seen: SystemTime::now(),
        };
        
        state.update_peer(peer);
        assert_eq!(state.peers.len(), 1);
        assert!(state.peers.contains_key(&peer_id));
    }

    #[test]
    fn test_file_transfer_management() {
        let mut state = TuiState::new();
        let transfer_id = Uuid::new_v4();
        let transfer = FileTransferInfo {
            id: transfer_id,
            filename: "test.txt".to_string(),
            progress: 0.5,
            total_size: 1024,
            peer_id: PeerId::new("peer".to_string()),
            is_upload: true,
        };
        
        state.update_file_transfer(transfer);
        assert_eq!(state.file_transfers.len(), 1);
        assert!(state.file_transfers.contains_key(&transfer_id));
        
        state.remove_file_transfer(&transfer_id);
        assert!(state.file_transfers.is_empty());
    }

    #[test]
    fn test_peer_selection() {
        let mut state = TuiState::new();
        
        // Add some peers
        for i in 0..3 {
            let peer_id = PeerId::new(format!("peer_{}", i));
            let peer = TuiPeer {
                id: peer_id,
                display_name: format!("Peer {}", i),
                status: PresenceStatus::Online,
                last_seen: SystemTime::now(),
            };
            state.update_peer(peer);
        }
        
        // Test navigation
        state.select_next_peer();
        assert!(state.peer_list_state.selected().is_some());
        
        state.select_previous_peer();
        assert!(state.peer_list_state.selected().is_some());
    }
}