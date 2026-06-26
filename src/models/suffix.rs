use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct GetSuffixAddressResponse {
    pub id: u64,
    pub suffix: String,
    pub public_key: String,
    pub private_key: String,
    pub address: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SuffixPoolStatus {
    pub suffix: String,
    pub available: usize,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SuffixGeneratorStatusResponse {
    pub pool_size: usize,
    pub suffixes: Vec<SuffixPoolStatus>,
}
