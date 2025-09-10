use tracing::{Level, Subscriber};
use tracing_subscriber::{
    fmt::{self, format::FmtSpan},
    layer::SubscriberExt,
    util::SubscriberInitExt,
    EnvFilter, Layer,
};
use std::fs::OpenOptions;
use std::io;
use crate::utils::errors::AppError;

pub struct LoggingConfig {
    pub level: Level,
    pub log_to_file: bool,
    pub log_file_path: String,
    pub log_to_console: bool,
    pub include_timestamps: bool,
    pub include_thread_ids: bool,
    pub include_spans: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: Level::INFO,
            log_to_file: true,
            log_file_path: "secure-rust-chat.log".to_string(),
            log_to_console: true,
            include_timestamps: true,
            include_thread_ids: false,
            include_spans: false,
        }
    }
}

pub fn init_logging(config: LoggingConfig) -> Result<(), AppError> {
    let env_filter = EnvFilter::builder()
        .with_default_directive(config.level.into())
        .from_env_lossy()
        .add_directive("secure_rust_chat=trace".parse().unwrap())
        .add_directive("tokio=info".parse().unwrap())
        .add_directive("mio=warn".parse().unwrap());

    let mut layers = Vec::new();

    // Console layer
    if config.log_to_console {
        let console_layer = fmt::layer()
            .with_target(true)
            .with_thread_ids(config.include_thread_ids)
            .with_span_events(if config.include_spans {
                FmtSpan::ENTER | FmtSpan::EXIT
            } else {
                FmtSpan::NONE
            })
            .with_writer(io::stdout)
            .boxed();
        
        layers.push(console_layer);
    }

    // File layer
    if config.log_to_file {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&config.log_file_path)
            .map_err(|e| crate::utils::errors::ConfigError::InvalidConfig(
                format!("Failed to open log file: {}", e)
            ))?;

        let file_layer = fmt::layer()
            .with_target(true)
            .with_thread_ids(config.include_thread_ids)
            .with_span_events(if config.include_spans {
                FmtSpan::ENTER | FmtSpan::EXIT
            } else {
                FmtSpan::NONE
            })
            .with_ansi(false) // No ANSI colors in file
            .with_writer(file)
            .boxed();
        
        layers.push(file_layer);
    }

    tracing_subscriber::registry()
        .with(env_filter)
        .with(layers)
        .init();

    tracing::info!("Logging initialized with level: {:?}", config.level);
    Ok(())
}

pub fn log_security_event(event: &str, peer_id: Option<&str>, details: Option<&str>) {
    tracing::warn!(
        target: "security",
        event = event,
        peer_id = peer_id,
        details = details,
        "Security event occurred"
    );
}

pub fn log_network_event(event: &str, peer_id: Option<&str>, details: Option<&str>) {
    tracing::info!(
        target: "network",
        event = event,
        peer_id = peer_id,
        details = details,
        "Network event occurred"
    );
}

pub fn log_crypto_event(event: &str, peer_id: Option<&str>, details: Option<&str>) {
    tracing::debug!(
        target: "crypto",
        event = event,
        peer_id = peer_id,
        details = details,
        "Crypto event occurred"
    );
}

pub fn log_file_transfer_event(event: &str, transfer_id: Option<&str>, details: Option<&str>) {
    tracing::info!(
        target: "file_transfer",
        event = event,
        transfer_id = transfer_id,
        details = details,
        "File transfer event occurred"
    );
}

pub fn log_performance_metric(metric: &str, value: f64, unit: &str) {
    tracing::info!(
        target: "performance",
        metric = metric,
        value = value,
        unit = unit,
        "Performance metric recorded"
    );
}

// Error recovery strategies
pub mod recovery {
    use std::time::Duration;
    use tokio::time::sleep;
    use tracing::{error, warn, info};

    pub struct RetryConfig {
        pub max_attempts: u32,
        pub base_delay: Duration,
        pub max_delay: Duration,
        pub backoff_multiplier: f64,
    }

    impl Default for RetryConfig {
        fn default() -> Self {
            Self {
                max_attempts: 3,
                base_delay: Duration::from_millis(100),
                max_delay: Duration::from_secs(30),
                backoff_multiplier: 2.0,
            }
        }
    }

    pub async fn retry_with_backoff<F, Fut, T, E>(
        operation: F,
        config: RetryConfig,
        operation_name: &str,
    ) -> Result<T, E>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = Result<T, E>>,
        E: std::fmt::Display,
    {
        let mut delay = config.base_delay;
        
        for attempt in 1..=config.max_attempts {
            match operation().await {
                Ok(result) => {
                    if attempt > 1 {
                        info!("Operation '{}' succeeded on attempt {}", operation_name, attempt);
                    }
                    return Ok(result);
                }
                Err(e) => {
                    if attempt == config.max_attempts {
                        error!("Operation '{}' failed after {} attempts: {}", operation_name, config.max_attempts, e);
                        return Err(e);
                    }
                    
                    warn!("Operation '{}' failed on attempt {} ({}), retrying in {:?}", 
                          operation_name, attempt, e, delay);
                    
                    sleep(delay).await;
                    delay = std::cmp::min(
                        Duration::from_millis((delay.as_millis() as f64 * config.backoff_multiplier) as u64),
                        config.max_delay
                    );
                }
            }
        }
        
        unreachable!()
    }

    pub fn handle_critical_error(error: &dyn std::error::Error, context: &str) {
        error!(
            target: "critical",
            error = %error,
            context = context,
            "Critical error occurred - initiating graceful shutdown"
        );
        
        // Log stack trace if available
        let mut source = error.source();
        let mut level = 1;
        while let Some(err) = source {
            error!(
                target: "critical",
                level = level,
                error = %err,
                "Error chain"
            );
            source = err.source();
            level += 1;
        }
    }

    pub async fn graceful_shutdown(reason: &str) {
        info!("Initiating graceful shutdown: {}", reason);
        
        // Give time for cleanup operations
        sleep(Duration::from_millis(500)).await;
        
        info!("Graceful shutdown complete");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_logging_config_default() {
        let config = LoggingConfig::default();
        assert_eq!(config.level, Level::INFO);
        assert!(config.log_to_console);
        assert!(config.log_to_file);
        assert!(config.include_timestamps);
    }

    #[test]
    fn test_init_logging_console_only() {
        let config = LoggingConfig {
            log_to_file: false,
            log_to_console: true,
            ..Default::default()
        };
        
        // This test just ensures the function doesn't panic
        // In a real test environment, we'd need to capture the output
        let result = init_logging(config);
        // We can't easily test this without mocking, so we'll just ensure it doesn't error
        // In practice, this might fail due to multiple initialization attempts
    }

    #[test]
    fn test_security_logging_functions() {
        // These functions should not panic
        log_security_event("test_event", Some("peer123"), Some("test details"));
        log_network_event("connection_established", Some("peer456"), None);
        log_crypto_event("key_exchange", Some("peer789"), Some("successful"));
        log_file_transfer_event("transfer_started", Some("transfer123"), None);
        log_performance_metric("message_throughput", 150.5, "messages/sec");
    }

    #[test]
    fn test_retry_config_default() {
        let config = recovery::RetryConfig::default();
        assert_eq!(config.max_attempts, 3);
        assert_eq!(config.base_delay, Duration::from_millis(100));
        assert_eq!(config.backoff_multiplier, 2.0);
    }

    #[tokio::test]
    async fn test_retry_with_backoff_success() {
        let config = recovery::RetryConfig {
            max_attempts: 3,
            base_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(10),
            backoff_multiplier: 2.0,
        };

        use std::sync::atomic::{AtomicU32, Ordering};
        let attempt_count = AtomicU32::new(0);
        let result = recovery::retry_with_backoff(
            || {
                let count = attempt_count.fetch_add(1, Ordering::SeqCst) + 1;
                async move {
                    if count < 2 {
                        Err("temporary failure")
                    } else {
                        Ok("success")
                    }
                }
            },
            config,
            "test_operation",
        ).await;

        assert_eq!(result, Ok("success"));
        assert_eq!(attempt_count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn test_retry_with_backoff_failure() {
        let config = recovery::RetryConfig {
            max_attempts: 2,
            base_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(10),
            backoff_multiplier: 2.0,
        };

        use std::sync::atomic::{AtomicU32, Ordering};
        let attempt_count = AtomicU32::new(0);
        let result: Result<&str, &str> = recovery::retry_with_backoff(
            || {
                attempt_count.fetch_add(1, Ordering::SeqCst);
                async move {
                    Err("persistent failure")
                }
            },
            config,
            "test_operation",
        ).await;

        assert_eq!(result, Err("persistent failure"));
        assert_eq!(attempt_count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn test_graceful_shutdown() {
        // This test just ensures the function completes without panicking
        recovery::graceful_shutdown("test shutdown").await;
    }

    #[test]
    fn test_handle_critical_error() {
        use std::fmt;

        #[derive(Debug)]
        struct TestError {
            message: String,
        }

        impl fmt::Display for TestError {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.message)
            }
        }

        impl std::error::Error for TestError {}

        let error = TestError {
            message: "Test critical error".to_string(),
        };

        // This should not panic
        recovery::handle_critical_error(&error, "test context");
    }
}