use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use std::collections::HashMap;
use std::sync::Arc;

use crate::config::SuffixGeneratorConfig;
use crate::models::{
    ApiResponse, GetSuffixAddressResponse, SuffixGeneratorStatusResponse, SuffixPoolStatus,
};
use crate::suffix::{SuffixGenerator, SuffixStorage};

pub struct SuffixAppState {
    pub generator: Arc<SuffixGenerator>,
    pub storage: Arc<SuffixStorage>,
    pub config: SuffixGeneratorConfig,
}

#[utoipa::path(
    get,
    path = "/api/v1/suffix/address",
    params(
        ("suffix" = String, Query, description = "The suffix to consume (must be in the configured list)")
    ),
    responses(
        (status = 200, description = "Successfully retrieved suffix address", body = ApiResponse<GetSuffixAddressResponse>),
        (status = 400, description = "Missing or invalid suffix parameter", body = ApiResponse<String>),
        (status = 404, description = "No addresses available for this suffix", body = ApiResponse<String>),
        (status = 500, description = "Internal server error", body = ApiResponse<String>)
    ),
    tag = "Suffix Address"
)]
pub async fn get_suffix_address(
    State(app_state): State<Arc<SuffixAppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<ApiResponse<GetSuffixAddressResponse>>, StatusCode> {
    // Missing suffix → 400
    let suffix = params.get("suffix").ok_or(StatusCode::BAD_REQUEST)?;

    // Suffix not in configured list → 400
    if !app_state.config.suffixes.contains(suffix) {
        return Err(StatusCode::BAD_REQUEST);
    }

    match app_state.storage.get_next_address(suffix) {
        Ok(Some(address_info)) => {
            let response = GetSuffixAddressResponse {
                id: address_info.id,
                suffix: address_info.suffix,
                public_key: address_info.address.public_key,
                private_key: address_info.address.private_key,
                address: address_info.address.address,
                created_at: address_info.created_at.to_rfc3339(),
            };

            Ok(Json(ApiResponse::success(response)))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(e) => {
            tracing::error!("Failed to get suffix address: {}", e);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/suffix/status",
    responses(
        (status = 200, description = "Suffix generator status", body = ApiResponse<SuffixGeneratorStatusResponse>),
        (status = 500, description = "Internal server error", body = ApiResponse<String>)
    ),
    tag = "Suffix Address"
)]
pub async fn get_suffix_status(
    State(app_state): State<Arc<SuffixAppState>>,
) -> Result<Json<ApiResponse<SuffixGeneratorStatusResponse>>, StatusCode> {
    match app_state.generator.get_counts().await {
        Ok(counts) => {
            // Output available count for each suffix in config order
            let suffixes = app_state
                .config
                .suffixes
                .iter()
                .map(|suffix| SuffixPoolStatus {
                    suffix: suffix.clone(),
                    available: counts.get(suffix).copied().unwrap_or(0),
                })
                .collect();

            let response = SuffixGeneratorStatusResponse {
                pool_size: app_state.config.pool_size,
                suffixes,
            };

            Ok(Json(ApiResponse::success(response)))
        }
        Err(e) => {
            tracing::error!("Failed to get suffix generator status: {}", e);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}
