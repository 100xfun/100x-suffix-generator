use axum::{routing::get, Router};
use std::sync::Arc;
use crate::handlers::{health_check, detailed_health_check, get_server_time, get_multi_timezone, get_suffix_address, get_suffix_status, SuffixAppState};
use crate::config::AppConfig;

pub fn health_routes() -> Router {
    Router::new()
        .route("/health", get(health_check))
        .route("/health/detailed", get(detailed_health_check))
}

pub fn time_routes() -> Router {
    Router::new()
        .route("/time", get(get_server_time))
        .route("/time/zones", get(get_multi_timezone))
}

pub fn suffix_routes() -> Router<Arc<SuffixAppState>> {
    Router::new()
        .route("/suffix/address", get(get_suffix_address))
}

pub fn suffix_status_routes() -> Router<Arc<SuffixAppState>> {
    Router::new()
        .route("/suffix/status", get(get_suffix_status))
}

pub fn api_routes(config: &AppConfig) -> (Router, Router<Arc<SuffixAppState>>, Router<Arc<SuffixAppState>>) {
    let api_prefix = &config.api_base_url();

    let time_api = Router::new().nest(api_prefix, time_routes());
    let suffix_api = Router::new().nest(api_prefix, suffix_routes());
    let suffix_status_api = Router::new().nest(api_prefix, suffix_status_routes());

    (time_api, suffix_api, suffix_status_api)
}

pub fn create_routes(config: &AppConfig) -> (Router, Router<Arc<SuffixAppState>>, Router<Arc<SuffixAppState>>) {
    let (time_api, suffix_api, suffix_status_api) = api_routes(config);

    let base_routes = Router::new()
        .merge(health_routes())
        .merge(time_api);

    (base_routes, suffix_api, suffix_status_api)
}
