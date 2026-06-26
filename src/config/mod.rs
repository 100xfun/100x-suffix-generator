use anyhow::Result;
use config::{Config, ConfigError, Environment, File};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub api: ApiConfig,
    pub logging: LoggingConfig,
    pub swagger: SwaggerConfig,
    pub suffix_generator: SuffixGeneratorConfig,
    pub rate_limit: RateLimitConfig,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    /// Whether to enable SSL/HTTPS. When enabled, both HTTP and HTTPS serve fully.
    #[serde(default)]
    pub ssl_enabled: bool,
    /// HTTPS listening port
    #[serde(default = "default_ssl_port")]
    pub ssl_port: u16,
    /// SSL certificate (PEM) path
    #[serde(default)]
    pub ssl_cert_path: String,
    /// SSL private key (PEM) path
    #[serde(default)]
    pub ssl_key_path: String,
}

fn default_ssl_port() -> u16 {
    443
}

impl ServerConfig {
    /// Validate cert/key paths are non-empty and exist when SSL is enabled.
    pub fn validate_ssl(&self) -> Result<()> {
        if !self.ssl_enabled {
            return Ok(());
        }
        if self.ssl_cert_path.is_empty() {
            anyhow::bail!("ssl_cert_path must not be empty when server.ssl_enabled=true");
        }
        if self.ssl_key_path.is_empty() {
            anyhow::bail!("ssl_key_path must not be empty when server.ssl_enabled=true");
        }
        if !std::path::Path::new(&self.ssl_cert_path).exists() {
            anyhow::bail!("SSL certificate file not found: {}", self.ssl_cert_path);
        }
        if !std::path::Path::new(&self.ssl_key_path).exists() {
            anyhow::bail!("SSL private key file not found: {}", self.ssl_key_path);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ApiConfig {
    pub base_path: String,
    pub version: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LoggingConfig {
    pub level: String,
    pub format: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SwaggerConfig {
    pub enabled: bool,
    pub path: String,
    pub title: String,
    pub description: String,
    pub version: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SuffixGeneratorConfig {
    pub pool_size: usize,
    pub batch_size: usize,
    pub db_path: String,
    /// List of suffixes to pre-generate; add or remove freely
    pub suffixes: Vec<String>,
    /// CPU throttle: milliseconds to sleep after each successfully generated address (0 = no sleep)
    pub sleep_ms_after_each: u64,
}

impl SuffixGeneratorConfig {
    /// Base58 alphabet (excludes 0 O I l)
    const BASE58_ALPHABET: &'static str =
        "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

    /// Startup validation: suffixes list must be non-empty; each suffix must be non-empty and contain only valid Base58 characters.
    pub fn validate(&self) -> Result<()> {
        if self.suffixes.is_empty() {
            anyhow::bail!("suffix_generator.suffixes must not be empty");
        }
        for suffix in &self.suffixes {
            if suffix.is_empty() {
                anyhow::bail!("suffix_generator.suffixes contains an empty suffix");
            }
            if let Some(c) = suffix
                .chars()
                .find(|c| !Self::BASE58_ALPHABET.contains(*c))
            {
                anyhow::bail!(
                    "suffix `{}` contains invalid Base58 character `{}` (Base58 excludes 0 O I l) — will never match",
                    suffix,
                    c
                );
            }
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct RateLimitConfig {
    pub max_requests_per_minute: u32,
    pub window_seconds: u64,
}

impl AppConfig {
    pub fn load() -> Result<Self, ConfigError> {
        let env = std::env::var("RUST_ENV").unwrap_or_else(|_| "development".into());
        
        let builder = Config::builder()
            // Default configuration file
            .add_source(File::with_name("config").required(false))
            // Environment-specific configuration file
            .add_source(File::with_name(&format!("config.{}", env)).required(false))
            // Environment variable overrides with underscore separator
            .add_source(Environment::with_prefix("APP").separator("_"));

        builder.build()?.try_deserialize()
    }

    pub fn server_address(&self) -> String {
        format!("{}:{}", self.server.host, self.server.port)
    }

    pub fn ssl_server_address(&self) -> String {
        format!("{}:{}", self.server.host, self.server.ssl_port)
    }

    pub fn api_base_url(&self) -> String {
        format!("{}/{}", self.api.base_path, self.api.version)
    }
}