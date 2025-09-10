use thiserror::Error;

#[derive(Debug, Error)]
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
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
}

#[derive(Debug, Error)]
pub enum NetworkError {
    #[error("Connection failed: {0}")]
    ConnectionFailed(String),
    
    #[error("Peer discovery failed: {0}")]
    DiscoveryFailed(String),
    
    #[error("Send failed: {0}")]
    SendFailed(String),
    
    #[error("Receive failed: {0}")]
    ReceiveFailed(String),
    
    #[error("Timeout occurred")]
    Timeout,
    
    #[error("Invalid address: {0}")]
    InvalidAddress(String),
}

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("Encryption failed: {0}")]
    EncryptionFailed(String),
    
    #[error("Decryption failed: {0}")]
    DecryptionFailed(String),
    
    #[error("Key generation failed: {0}")]
    KeyGenerationFailed(String),
    
    #[error("Key exchange failed: {0}")]
    KeyExchangeFailed(String),
    
    #[error("Invalid key format")]
    InvalidKeyFormat,
    
    #[error("Authentication failed")]
    AuthenticationFailed,
}

#[derive(Debug, Error)]
pub enum FileTransferError {
    #[error("File not found: {0}")]
    FileNotFound(String),
    
    #[error("Transfer interrupted")]
    TransferInterrupted,
    
    #[error("Integrity check failed")]
    IntegrityCheckFailed,
    
    #[error("Invalid chunk: {0}")]
    InvalidChunk(String),
    
    #[error("Transfer timeout")]
    TransferTimeout,
    
    #[error("File too large: {0} bytes")]
    FileTooLarge(u64),
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
    
    #[error("Missing required field: {0}")]
    MissingField(String),
    
    #[error("Configuration file not found: {0}")]
    FileNotFound(String),
    
    #[error("Parse error: {0}")]
    ParseError(String),
}