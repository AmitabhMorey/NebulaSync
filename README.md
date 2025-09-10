# SecureRustChat

A secure, peer-to-peer chat application built in Rust with end-to-end encryption, file transfer capabilities, and presence detection.

## Features

- **End-to-End Encryption**: All messages and files are encrypted using AES-GCM with perfect forward secrecy
- **Peer-to-Peer Communication**: Direct communication without central servers using mDNS discovery
- **Secure File Transfer**: Chunked file transfers with integrity verification and resume capability
- **Presence Detection**: Real-time peer status tracking with heartbeat protocol
- **Cross-Platform**: Runs on Windows, macOS, and Linux
- **Command-Line Interface**: Simple and intuitive CLI with optional TUI support
- **Comprehensive Testing**: Extensive unit and integration test coverage

## Security Features

- **AES-GCM Encryption**: Authenticated encryption for message confidentiality and integrity
- **X25519 Key Exchange**: Elliptic curve Diffie-Hellman for secure key derivation
- **Perfect Forward Secrecy**: Ephemeral session keys for each peer connection
- **Message Authentication**: Prevents tampering and ensures message authenticity
- **Secure Key Storage**: Integration with OS keyring for credential management

## Architecture

The application follows a modular architecture with clear separation of concerns:

- **Networking Layer**: TCP connections with mDNS peer discovery
- **Cryptography Engine**: Ring-based cryptographic operations
- **Messaging System**: Secure message handling with serialization
- **File Transfer**: Chunked transfers with integrity verification
- **Presence Management**: Heartbeat-based peer status tracking
- **User Interface**: CLI and optional TUI interfaces

## Installation

### Prerequisites

- Rust 1.70 or later
- Cargo package manager

### Building from Source

```bash
# Clone the repository
git clone <repository-url>
cd secure-rust-chat

# Build the application
cargo build --release

# Run tests
cargo test

# Install locally
cargo install --path .
```

## Usage

### Basic Usage

```bash
# Start the application
./target/release/secure-rust-chat

# Or with custom configuration
./target/release/secure-rust-chat --config config.toml
```

### Configuration

Create a `config.toml` file to customize settings:

```toml
username = "your_username"
discovery_port = 5353
chat_port = 8080
heartbeat_interval_secs = 10
connection_timeout_secs = 30
max_file_size_mb = 100
log_level = "info"
```

### Commands

Once running, use these commands:

- `/help` - Show available commands
- `/peers` - List discovered peers
- `/connect <peer_id>` - Connect to a peer
- `/send <message>` - Send a text message
- `/file <path>` - Send a file
- `/status <status>` - Change your status (online/away/busy)
- `/quit` - Exit the application

## Development

### Project Structure

```
src/
├── auth/           # Authentication and session management
├── crypto/         # Cryptographic operations
├── file_transfer/  # File sharing functionality
├── messaging/      # Message handling and routing
├── networking/     # Network connections and discovery
├── presence/       # Peer status and heartbeat management
├── ui/            # User interface (CLI/TUI)
├── utils/         # Utilities, logging, and configuration
├── lib.rs         # Library exports
└── main.rs        # Application entry point
```

### Running Tests

```bash
# Run all tests
cargo test

# Run unit tests only
cargo test --lib

# Run integration tests only
cargo test --test integration_tests

# Run with verbose output
cargo test -- --nocapture
```

### Features

The application supports optional features:

```bash
# Build with TUI support (default)
cargo build --features tui

# Build CLI-only version
cargo build --features cli-only --no-default-features
```

## Security Considerations

- **Network Security**: All communication is encrypted end-to-end
- **Key Management**: Session keys are ephemeral and rotated regularly
- **Authentication**: Mutual authentication prevents unauthorized connections
- **File Integrity**: SHA-256 hashing ensures file transfer integrity
- **Memory Safety**: Rust's ownership system prevents common security vulnerabilities

## Performance

- **Efficient Serialization**: Uses Bincode for fast message serialization
- **Async I/O**: Built on Tokio for high-performance networking
- **Chunked Transfers**: Large files are transferred in manageable chunks
- **Connection Pooling**: Maintains persistent connections for better performance

## Troubleshooting

### Common Issues

1. **Peer Discovery Not Working**

   - Ensure mDNS is enabled on your network
   - Check firewall settings for UDP port 5353
   - Verify peers are on the same network segment

2. **Connection Failures**

   - Check if the chat port (default 8080) is available
   - Verify network connectivity between peers
   - Review logs for detailed error information

3. **File Transfer Issues**
   - Ensure sufficient disk space for file transfers
   - Check file permissions for read/write access
   - Verify file size is within configured limits

### Logging

Enable detailed logging for debugging:

```bash
RUST_LOG=debug ./target/release/secure-rust-chat
```

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

### Development Guidelines

- Follow Rust coding conventions
- Add tests for new functionality
- Update documentation as needed
- Ensure all tests pass before submitting

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Acknowledgments

- Built with [Rust](https://www.rust-lang.org/)
- Cryptography powered by [Ring](https://github.com/briansmith/ring)
- Async runtime provided by [Tokio](https://tokio.rs/)
- mDNS discovery using [mdns-sd](https://github.com/keepsimple1/mdns-sd)
- Serialization with [Serde](https://serde.rs/)

## Project Status

✅ **Complete** - All core features have been implemented and tested:

- ✅ End-to-end encryption with AES-GCM
- ✅ Peer-to-peer networking with mDNS discovery
- ✅ Secure file transfer with chunking and resume
- ✅ Presence detection and heartbeat protocol
- ✅ Authentication and session management
- ✅ Command-line interface (CLI)
- ✅ Terminal user interface (TUI) - optional
- ✅ Comprehensive test suite (114 unit tests, 11 integration tests)
- ✅ Error handling and logging system
- ✅ Configuration management

## Future Enhancements

- [ ] GUI interface using a native Rust framework
- [ ] Group chat functionality
- [ ] Voice/video calling support
- [ ] Mobile application support
- [ ] Plugin system for extensibility
- [ ] Advanced file sharing features (folders, sync)
- [ ] Message history and search
- [ ] Custom themes and UI customization

## Support

For questions, issues, or contributions, please:

1. Check the [Issues](../../issues) page for existing problems
2. Create a new issue with detailed information
3. Join our community discussions
4. Review the documentation and examples

---

**Note**: This is a demonstration project showcasing secure peer-to-peer communication in Rust. While it implements strong cryptographic practices, it should be thoroughly audited before use in production environments.
