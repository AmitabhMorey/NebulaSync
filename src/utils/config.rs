use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use crate::utils::errors::{ConfigError, AppError};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Config {
    pub username: String,
    pub discovery_port: u16,
    pub chat_port: u16,
    pub heartbeat_interval_secs: u64,
    pub connection_timeout_secs: u64,
    pub max_file_size_mb: u64,
    pub log_level: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            username: "anonymous".to_string(),
            discovery_port: 5353,
            chat_port: 8080,
            heartbeat_interval_secs: 10,
            connection_timeout_secs: 30,
            max_file_size_mb: 100,
            log_level: "info".to_string(),
        }
    }
}

impl Config {
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, AppError> {
        let content = fs::read_to_string(&path)
            .map_err(|_| ConfigError::FileNotFound(path.as_ref().display().to_string()))?;
        
        let config: Config = toml::from_str(&content)
            .map_err(|e| ConfigError::ParseError(e.to_string()))?;
        
        config.validate()?;
        Ok(config)
    }
    
    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<(), AppError> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| ConfigError::ParseError(e.to_string()))?;
        
        fs::write(path, content)?;
        Ok(())
    }
    
    pub fn validate(&self) -> Result<(), AppError> {
        if self.username.is_empty() {
            return Err(ConfigError::MissingField("username".to_string()).into());
        }
        
        if self.discovery_port == 0 {
            return Err(ConfigError::InvalidConfig("discovery_port cannot be 0".to_string()).into());
        }
        
        if self.chat_port == 0 {
            return Err(ConfigError::InvalidConfig("chat_port cannot be 0".to_string()).into());
        }
        
        if self.heartbeat_interval_secs == 0 {
            return Err(ConfigError::InvalidConfig("heartbeat_interval_secs cannot be 0".to_string()).into());
        }
        
        if self.connection_timeout_secs == 0 {
            return Err(ConfigError::InvalidConfig("connection_timeout_secs cannot be 0".to_string()).into());
        }
        
        Ok(())
    }
}
#[
cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;
    use std::io::Write;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.username, "anonymous");
        assert_eq!(config.discovery_port, 5353);
        assert_eq!(config.chat_port, 8080);
        assert_eq!(config.heartbeat_interval_secs, 10);
        assert_eq!(config.connection_timeout_secs, 30);
        assert_eq!(config.max_file_size_mb, 100);
        assert_eq!(config.log_level, "info");
    }

    #[test]
    fn test_config_validation() {
        let mut config = Config::default();
        assert!(config.validate().is_ok());

        config.username = "".to_string();
        assert!(config.validate().is_err());

        config.username = "test".to_string();
        config.discovery_port = 0;
        assert!(config.validate().is_err());

        config.discovery_port = 5353;
        config.chat_port = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_save_and_load() {
        let config = Config {
            username: "testuser".to_string(),
            discovery_port: 1234,
            chat_port: 5678,
            heartbeat_interval_secs: 15,
            connection_timeout_secs: 45,
            max_file_size_mb: 200,
            log_level: "debug".to_string(),
        };

        let mut temp_file = NamedTempFile::new().unwrap();
        let config_content = r#"
username = "testuser"
discovery_port = 1234
chat_port = 5678
heartbeat_interval_secs = 15
connection_timeout_secs = 45
max_file_size_mb = 200
log_level = "debug"
"#;
        temp_file.write_all(config_content.as_bytes()).unwrap();

        let loaded_config = Config::load_from_file(temp_file.path()).unwrap();
        assert_eq!(config.username, loaded_config.username);
        assert_eq!(config.discovery_port, loaded_config.discovery_port);
        assert_eq!(config.chat_port, loaded_config.chat_port);
        assert_eq!(config.heartbeat_interval_secs, loaded_config.heartbeat_interval_secs);
        assert_eq!(config.connection_timeout_secs, loaded_config.connection_timeout_secs);
        assert_eq!(config.max_file_size_mb, loaded_config.max_file_size_mb);
        assert_eq!(config.log_level, loaded_config.log_level);
    }

    #[test]
    fn test_config_load_nonexistent_file() {
        let result = Config::load_from_file("nonexistent.toml");
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), AppError::Config(ConfigError::FileNotFound(_))));
    }
}