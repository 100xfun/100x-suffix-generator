use serde::{Deserialize, Serialize};
use solana_sdk::signature::{Keypair, Signer};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuffixAddress {
    pub public_key: String,
    pub private_key: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuffixAddressInfo {
    pub id: u64,
    /// The suffix this address satisfies, so a retrieved address is self-describing
    pub suffix: String,
    pub address: SuffixAddress,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl SuffixAddress {
    /// Generate a keypair whose Base58 pubkey ends with `suffix`.
    pub fn generate(suffix: &str) -> Option<Self> {
        const MAX_ATTEMPTS: usize = 10_000_000; // 10 million

        for attempt in 1..=MAX_ATTEMPTS {
            let keypair = Keypair::new();
            let pubkey = keypair.pubkey();
            let address_str = pubkey.to_string();

            if address_str.ends_with(suffix) {
                return Some(Self {
                    public_key: pubkey.to_string(),
                    private_key: bs58::encode(&keypair.to_bytes()).into_string(),
                    address: address_str,
                });
            }

            // Log progress every 100k attempts
            if attempt % 100_000 == 0 {
                tracing::debug!(
                    "Suffix `{}` address generation attempt {}/{}",
                    suffix,
                    attempt,
                    MAX_ATTEMPTS
                );
            }
        }

        tracing::warn!(
            "Failed to generate suffix `{}` address after {} attempts",
            suffix,
            MAX_ATTEMPTS
        );
        None
    }

    pub fn from_keypair(keypair: &Keypair) -> Self {
        let pubkey = keypair.pubkey();
        Self {
            public_key: pubkey.to_string(),
            private_key: bs58::encode(&keypair.to_bytes()).into_string(),
            address: pubkey.to_string(),
        }
    }

    pub fn to_keypair(&self) -> Result<Keypair, Box<dyn std::error::Error>> {
        let private_key_bytes = bs58::decode(&self.private_key).into_vec()?;
        Ok(Keypair::try_from(&private_key_bytes[..])?)
    }
}
