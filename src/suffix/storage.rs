use anyhow::{Result, Context};
use sled::Db;
use std::path::Path;

use super::address::{SuffixAddress, SuffixAddressInfo};

#[derive(Clone)]
pub struct SuffixStorage {
    db: Db,
}

impl SuffixStorage {
    pub fn new<P: AsRef<Path>>(db_path: P) -> Result<Self> {
        let db = sled::open(db_path)?;
        Ok(Self { db })
    }

    pub fn store_address(&self, suffix: &str, address: SuffixAddress) -> Result<u64> {
        let id = self.next_id(suffix)?;
        let address_info = SuffixAddressInfo {
            id,
            suffix: suffix.to_string(),
            address,
            created_at: chrono::Utc::now(),
        };

        let key = format!("address:{}:{:010}", suffix, id);
        let value = serde_json::to_vec(&address_info)
            .context("Failed to serialize address info")?;

        self.db.insert(key.as_bytes(), value)?;

        Ok(id)
    }

    pub fn get_next_address(&self, suffix: &str) -> Result<Option<SuffixAddressInfo>> {
        let prefix = format!("address:{}:", suffix);
        for result in self.db.scan_prefix(prefix.as_bytes()) {
            let (key, value) = result?;
            let address_info: SuffixAddressInfo = serde_json::from_slice(&value)
                .context("Failed to deserialize address info")?;

            self.db.remove(&key)?;
            return Ok(Some(address_info));
        }

        Ok(None)
    }

    pub fn count_addresses(&self, suffix: &str) -> Result<usize> {
        let prefix = format!("address:{}:", suffix);
        let count = self.db.scan_prefix(prefix.as_bytes()).count();
        Ok(count)
    }

    pub fn clear_all_addresses(&self, suffix: &str) -> Result<()> {
        let prefix = format!("address:{}:", suffix);
        let keys: Vec<_> = self.db.scan_prefix(prefix.as_bytes())
            .map(|result| result.unwrap().0)
            .collect();

        for key in keys {
            self.db.remove(&key)?;
        }

        self.db.flush()?;
        Ok(())
    }

    fn next_id(&self, suffix: &str) -> Result<u64> {
        let counter_key = format!("counter:{}", suffix);
        let id = self.db
            .update_and_fetch(counter_key.as_bytes(), |old| {
                let current = old
                    .map(|bytes| {
                        let mut array = [0u8; 8];
                        array.copy_from_slice(bytes);
                        u64::from_be_bytes(array)
                    })
                    .unwrap_or(0);
                Some((current + 1).to_be_bytes().to_vec())
            })?
            .context("Failed to update counter")?;

        let mut array = [0u8; 8];
        array.copy_from_slice(&id);
        Ok(u64::from_be_bytes(array))
    }
}
