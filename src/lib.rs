//! SecureRustChat - A secure peer-to-peer chat application
//! 
//! This library provides the core functionality for secure peer-to-peer communication
//! with end-to-end encryption, file transfer, and presence detection.

pub mod auth;
pub mod crypto;
pub mod file_transfer;
pub mod messaging;
pub mod networking;
pub mod presence;
pub mod ui;
pub mod utils;

// Re-export commonly used types
pub use messaging::types::{PeerId, Message, MessageType};
pub use crypto::engine::{CryptoEngine, Encryption};
pub use networking::discovery::{PeerDiscovery, MdnsDiscovery};
pub use networking::connection::{ConnectionManager, TcpConnectionManager, Connection};
pub use auth::session::AuthenticationProtocol;
pub use utils::errors::AppError;
pub use utils::config::Config;