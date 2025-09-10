# Design Document

## Overview

SecureRustChat is architected as a modular, peer-to-peer chat application leveraging Rust's safety guarantees and performance characteristics. The system uses a layered architecture with clear separation between networking, cryptography, messaging, and user interface concerns. The design emphasizes security-first principles, with all communications encrypted end-to-end using modern cryptographic primitives.

## Architecture

The application follows a modular architecture with the following high-level components:

```
┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐
│   User Interface│    │   Application   │    │   Networking    │
│   (CLI/TUI)     │◄──►│   Controller    │◄──►│   Layer         │
└─────────────────┘    └─────────────────┘    └─────────────────┘
                                │
                                ▼
┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐
│   File System   │    │   Cryptography  │    │   Peer Discovery│
│   Handler       │◄──►│   Engine        │    │   (mDNS)        │
└─────────────────┘    └─────────────────┘    └─────────────────┘
```

### Core Modules

1. **Networking Module** (`src/networking/`): Handles peer discovery, connection management, and message transport
2. **Cryptography Module** (`src/crypto/`): Manages encryption, decryption, key exchange, and authentication
3. **Messaging Module** (`src/messaging/`): Handles message serialization, queuing, and delivery
4. **File Transfer Module** (`src/file_transfer/`): Manages secure file sharing with chunking and integrity verification
5. **Presence Module** (`src/presence/`): Tracks peer status and heartbeat management
6. **UI Module** (`src/ui/`): Provides command-line or terminal user interface
7. **Utils Module** (`src/utils/`): Common utilities, logging, and configuration

## Components and Interfaces

### Networking Layer

**Technology Stack:**
- **Tokio**: Async runtime for non-blocking I/O operations
- **mDNS-SD**: Service discovery for peer detection on local networks
- **TCP Streams**: Reliable message transport between peers

**Key Components:**

```rust
// Core networking traits
pub trait PeerDiscovery {
    async fn start_discovery(&self) -> Result<(), NetworkError>;
    async fn advertise_service(&self, service_info: ServiceInfo) -> Result<(), NetworkError>;
    fn on_peer_discovered(&self, callback: Box<dyn Fn(PeerInfo) + Send + Sync>);
}

pub trait ConnectionManager {
    async fn connect_to_peer(&self, peer: PeerInfo) -> Result<Connection, NetworkError>;
    async fn accept_connection(&self) -> Result<Connection, NetworkError>;
    async fn send_message(&self, conn: &Connection, message: EncryptedMessage) -> Result<(), NetworkError>;
    async fn receive_message(&self, conn: &Connection) -> Result<EncryptedMessage, NetworkError>;
}
```

**Connection Management:**
- Maintains active peer connections in a concurrent HashMap
- Implements connection pooling and automatic reconnection
- Handles graceful connection shutdown and cleanup

### Cryptography Engine

**Technology Stack:**
- **Ring**: High-performance cryptographic primitives
- **AES-GCM**: Authenticated encryption for message confidentiality and integrity
- **X25519**: Elliptic curve Diffie-Hellman for key exchange
- **HKDF**: Key derivation for session keys

**Key Components:**

```rust
pub struct CryptoEngine {
    private_key: StaticSecret,
    session_keys: HashMap<PeerId, SessionKey>,
}

pub trait Encryption {
    fn encrypt_message(&self, plaintext: &[u8], peer_id: &PeerId) -> Result<EncryptedData, CryptoError>;
    fn decrypt_message(&self, ciphertext: &EncryptedData, peer_id: &PeerId) -> Result<Vec<u8>, CryptoError>;
    fn derive_session_key(&self, peer_public_key: &PublicKey) -> Result<SessionKey, CryptoError>;
}
```

**Security Features:**
- Perfect Forward Secrecy through ephemeral key exchange
- Message authentication to prevent tampering
- Secure key storage using OS keyring integration
- Constant-time operations to prevent timing attacks

### Messaging System

**Technology Stack:**
- **Serde**: Serialization framework with Bincode for efficiency
- **UUID**: Unique message identification
- **Tokio Channels**: Async message queuing

**Message Types:**

```rust
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum MessageType {
    Text { content: String, timestamp: SystemTime },
    FileTransfer { metadata: FileMetadata, chunk_data: Option<Vec<u8>> },
    Heartbeat { status: PresenceStatus },
    Authentication { challenge: Vec<u8>, response: Option<Vec<u8>> },
    KeyExchange { public_key: Vec<u8> },
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Message {
    pub id: Uuid,
    pub sender: PeerId,
    pub recipient: PeerId,
    pub message_type: MessageType,
    pub sequence_number: u64,
}
```

### File Transfer System

**Design Principles:**
- Chunked transfer for large files (default 64KB chunks)
- Cryptographic integrity verification using SHA-256
- Resume capability for interrupted transfers
- Progress tracking and bandwidth throttling

**Key Components:**

```rust
pub struct FileTransferManager {
    active_transfers: HashMap<TransferId, TransferState>,
    chunk_size: usize,
}

pub struct FileMetadata {
    pub name: String,
    pub size: u64,
    pub hash: [u8; 32], // SHA-256
    pub chunk_count: u32,
}
```

### Presence Management

**Heartbeat Protocol:**
- Send heartbeat every 10 seconds
- Mark peer offline after 30 seconds of silence
- Include status information (available, away, busy)

```rust
pub enum PresenceStatus {
    Online,
    Away,
    Busy,
    Offline,
}

pub struct PresenceManager {
    peer_status: HashMap<PeerId, (PresenceStatus, SystemTime)>,
    heartbeat_interval: Duration,
}
```

## Data Models

### Core Data Structures

```rust
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct PeerId(pub String);

#[derive(Debug, Clone)]
pub struct PeerInfo {
    pub id: PeerId,
    pub display_name: String,
    pub address: SocketAddr,
    pub public_key: Vec<u8>,
}

#[derive(Debug)]
pub struct Connection {
    pub peer_id: PeerId,
    pub stream: TcpStream,
    pub last_activity: SystemTime,
}

#[derive(Debug)]
pub struct EncryptedData {
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
    pub tag: [u8; 16],
}
```

### Configuration

```rust
#[derive(Serialize, Deserialize, Debug)]
pub struct Config {
    pub username: String,
    pub discovery_port: u16,
    pub chat_port: u16,
    pub heartbeat_interval_secs: u64,
    pub connection_timeout_secs: u64,
    pub max_file_size_mb: u64,
    pub log_level: String,
}
```

## Error Handling

### Error Types Hierarchy

```rust
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Network error: {0}")]
    Network(#[from] NetworkError),
    
    #[error("Cryptography error: {0}")]
    Crypto(#[from] CryptoError),
    
    #[error("File transfer error: {0}")]
    FileTransfer(#[from] FileTransferError),
    
    #[error("Authentication error: {0}")]
    Authentication(String),
    
    #[error("Configuration error: {0}")]
    Config(#[from] ConfigError),
}
```

### Error Recovery Strategies

1. **Network Errors**: Automatic retry with exponential backoff
2. **Crypto Errors**: Immediate failure with security logging
3. **File Transfer Errors**: Resume from last successful chunk
4. **Authentication Errors**: Prompt for re-authentication
5. **Configuration Errors**: Fall back to default values where safe

## Testing Strategy

### Unit Testing

1. **Cryptography Module**: Test against known vectors, verify encryption/decryption roundtrips
2. **Networking Module**: Mock TCP connections, test connection lifecycle
3. **Message Serialization**: Verify Serde compatibility and data integrity
4. **File Transfer**: Test chunking, integrity verification, and resume functionality

### Integration Testing

1. **End-to-End Message Flow**: Full message encryption, transmission, and decryption
2. **Peer Discovery**: Test mDNS service advertisement and discovery
3. **File Transfer**: Complete file sharing workflow with integrity verification
4. **Authentication**: Full handshake and session establishment

### Security Testing

1. **Cryptographic Correctness**: Verify proper key derivation and encryption
2. **Authentication Bypass**: Attempt to connect without proper credentials
3. **Message Tampering**: Verify integrity checking prevents modified messages
4. **Timing Attacks**: Ensure constant-time cryptographic operations

### Performance Testing

1. **Message Throughput**: Measure messages per second under load
2. **File Transfer Speed**: Benchmark large file transfers
3. **Memory Usage**: Profile memory consumption during operation
4. **Connection Scaling**: Test with multiple simultaneous peers

## Dependencies

### Primary Dependencies

```toml
[dependencies]
tokio = { version = "1.0", features = ["full"] }
ring = "0.17"
serde = { version = "1.0", features = ["derive"] }
bincode = "1.3"
uuid = { version = "1.0", features = ["v4", "serde"] }
thiserror = "1.0"
tracing = "0.1"
tracing-subscriber = "0.3"
mdns-sd = "0.7"
ratatui = { version = "0.24", optional = true }
crossterm = { version = "0.27", optional = true }

[dev-dependencies]
tokio-test = "0.4"
tempfile = "3.0"
```

### Optional Features

```toml
[features]
default = ["tui"]
tui = ["ratatui", "crossterm"]
cli-only = []
```

This design provides a solid foundation for implementing a secure, performant peer-to-peer chat application while maintaining modularity and testability throughout the codebase.