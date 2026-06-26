use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{sleep, Duration};
use tracing::{info, error};

use crate::config::SuffixGeneratorConfig;
use super::address::SuffixAddress;
use super::storage::SuffixStorage;

pub struct SuffixGenerator {
    storage: Arc<SuffixStorage>,
    config: SuffixGeneratorConfig,
    is_running: Arc<Mutex<bool>>,
}

impl SuffixGenerator {
    pub fn new(storage: Arc<SuffixStorage>, config: SuffixGeneratorConfig) -> Self {
        Self {
            storage,
            config,
            is_running: Arc::new(Mutex::new(false)),
        }
    }

    pub async fn start(&self) -> Result<()> {
        {
            let mut running = self.is_running.lock().await;
            if *running {
                return Ok(());
            }
            *running = true;
        }

        info!(
            "Starting suffix address generator for suffixes: {:?}",
            self.config.suffixes
        );

        // Spawn a serial maintenance loop for each configured suffix
        for suffix in &self.config.suffixes {
            let storage = Arc::clone(&self.storage);
            let is_running = Arc::clone(&self.is_running);
            let suffix = suffix.clone();
            let pool_size = self.config.pool_size;
            let sleep_ms = self.config.sleep_ms_after_each;

            tokio::spawn(async move {
                Self::run_loop(storage, is_running, suffix, pool_size, sleep_ms).await;
            });
        }

        Ok(())
    }

    /// Maintenance loop for a single suffix: generates one address serially when the pool is not full, then sleeps `sleep_ms` after storing a hit.
    async fn run_loop(
        storage: Arc<SuffixStorage>,
        is_running: Arc<Mutex<bool>>,
        suffix: String,
        pool_size: usize,
        sleep_ms: u64,
    ) {
        loop {
            {
                let running = is_running.lock().await;
                if !*running {
                    break;
                }
            }

            let count = match storage.count_addresses(&suffix) {
                Ok(c) => c,
                Err(e) => {
                    error!("Failed to check address count for suffix `{}`: {}", suffix, e);
                    sleep(Duration::from_secs(5)).await;
                    continue;
                }
            };

            // Pool full — idle-wait without burning CPU
            if count >= pool_size {
                sleep(Duration::from_secs(5)).await;
                continue;
            }

            info!(
                "Suffix `{}`: pool {}/{}, generating one more",
                suffix, count, pool_size
            );

            // Generate in a blocking thread pool to avoid blocking tokio workers
            let suffix_clone = suffix.clone();
            let result = tokio::task::spawn_blocking(move || SuffixAddress::generate(&suffix_clone)).await;
            let generated = match result {
                Ok(v) => v,
                Err(e) => {
                    error!("Suffix `{}`: spawn_blocking panicked: {}", suffix, e);
                    sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };
            match generated {
                Some(address) => match storage.store_address(&suffix, address) {
                    Ok(id) => {
                        info!("Suffix `{}`: stored address with ID {}", suffix, id);
                    }
                    Err(e) => {
                        error!("Suffix `{}`: failed to store address: {}", suffix, e);
                    }
                },
                None => {
                    error!(
                        "Suffix `{}`: failed to generate address within attempt limit",
                        suffix
                    );
                }
            }

            // CPU throttle: sleep after storing a hit to reduce average CPU usage
            if sleep_ms > 0 {
                sleep(Duration::from_millis(sleep_ms)).await;
            }
        }

        info!("Suffix `{}` address generator stopped", suffix);
    }

    pub async fn stop(&self) {
        let mut running = self.is_running.lock().await;
        *running = false;
        info!("Stopping suffix address generator");
    }

    /// Returns the current available address count for each suffix.
    pub async fn get_counts(&self) -> Result<HashMap<String, usize>> {
        let mut counts = HashMap::new();
        for suffix in &self.config.suffixes {
            let count = self.storage.count_addresses(suffix)?;
            counts.insert(suffix.clone(), count);
        }
        Ok(counts)
    }
}
