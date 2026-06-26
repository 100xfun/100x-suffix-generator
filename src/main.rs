use anyhow::Result;
use SuffixServer::{config::AppConfig, utils::load_env, run_server};

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables
    load_env()?;

    // Load configuration
    let config = AppConfig::load()
        .map_err(|e| anyhow::anyhow!("Failed to load config: {}", e))?;

    // Validate suffix config (non-empty + valid Base58 characters)
    config.suffix_generator.validate()
        .map_err(|e| anyhow::anyhow!("Config validation failed: {}", e))?;

    // Validate SSL config (cert/key must exist when enabled)
    config.server.validate_ssl()
        .map_err(|e| anyhow::anyhow!("SSL config validation failed: {}", e))?;

    // Run server
    run_server(config).await
}
