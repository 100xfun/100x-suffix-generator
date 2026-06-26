pub mod config;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod routes;
pub mod utils;
pub mod suffix;

use axum::{Extension, Router};
use axum_server::tls_rustls::RustlsConfig;
use tower::ServiceBuilder;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;
use std::sync::Arc;

use crate::config::AppConfig;
use crate::middleware::{cors_layer, logging_layer, RateLimiter, rate_limit_middleware};
use crate::routes::create_routes;
use crate::handlers::SuffixAppState;
use crate::suffix::{SuffixGenerator, SuffixStorage};

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::handlers::health::health_check,
        crate::handlers::health::detailed_health_check,
        crate::handlers::time::get_server_time,
        crate::handlers::time::get_multi_timezone,
        crate::handlers::suffix::get_suffix_address,
        crate::handlers::suffix::get_suffix_status,
    ),
    components(schemas(
        crate::models::ApiResponse<crate::models::HealthResponse>,
        crate::models::ApiResponse<crate::models::ServerTimeResponse>,
        crate::models::ApiResponse<crate::models::GetSuffixAddressResponse>,
        crate::models::ApiResponse<crate::models::SuffixGeneratorStatusResponse>,
        crate::models::ApiResponse<serde_json::Value>,
        crate::models::HealthResponse,
        crate::models::ServerTimeResponse,
        crate::models::GetSuffixAddressResponse,
        crate::models::SuffixGeneratorStatusResponse,
        crate::models::SuffixPoolStatus,
        crate::models::TimeQuery,
    )),
    tags(
        (name = "Time Service", description = "APIs for getting server time"),
        (name = "Health Check", description = "Service health status check"),
        (name = "Suffix Address", description = "APIs for suffix address generation and management")
    ),
    info(
        title = "Suffix Address Server API",
        description = "API documentation for suffix address server project - designed with layered architecture",
        version = "1.0.0"
    )
)]
pub struct ApiDoc;

pub async fn create_app(config: AppConfig) -> anyhow::Result<(Router, Arc<SuffixGenerator>)> {
    // Initialize suffix storage
    let storage = Arc::new(SuffixStorage::new(&config.suffix_generator.db_path)?);

    // Initialize suffix generator
    let generator = Arc::new(SuffixGenerator::new(
        Arc::clone(&storage),
        config.suffix_generator.clone(),
    ));

    // Create suffix app state
    let suffix_state = Arc::new(SuffixAppState {
        generator: Arc::clone(&generator),
        storage,
        config: config.suffix_generator.clone(),
    });

    // Create rate limiter
    let rate_limiter = RateLimiter::new(
        config.rate_limit.max_requests_per_minute,
        config.rate_limit.window_seconds,
    );

    let (base_routes, suffix_routes, suffix_status_routes) = create_routes(&config);

    let mut app = Router::new()
        .merge(base_routes)
        .merge(suffix_status_routes.with_state(Arc::clone(&suffix_state)))
        .merge(suffix_routes.with_state(suffix_state));

    // Add Swagger UI if enabled
    if config.swagger.enabled {
        let swagger_path = config.swagger.path.clone();
        let swagger_url = format!("{}/openapi.json", swagger_path.trim_end_matches('/'));
        app = app.merge(
            SwaggerUi::new(swagger_path)
                .url(swagger_url, ApiDoc::openapi())
        );
    }

    // Add middleware layers
    app = app.layer(
        ServiceBuilder::new()
            .layer(logging_layer())
            .layer(cors_layer())
    );

    Ok((app, generator))
}

pub async fn run_server(config: AppConfig) -> anyhow::Result<()> {
    // Initialize logging
    init_logging(&config.logging.level);

    // Create database directory if it doesn't exist
    if let Some(parent) = std::path::Path::new(&config.suffix_generator.db_path).parent() {
        std::fs::create_dir_all(parent)?;
    }

    let (app, generator) = create_app(config.clone()).await?;

    // Start suffix address generator
    generator.start().await?;
    
    let addr = config.server_address();

    tracing::info!("🚀 Server started successfully!");
    tracing::info!("📡 Listening on: http://{}", addr);

    if config.swagger.enabled {
        tracing::info!("📊 API Documentation: http://{}{}", addr, config.swagger.path);
    }

    tracing::info!("⏰ Time API: http://{}{}/time", addr, config.api_base_url());
    tracing::info!("🔑 Suffix Address API: http://{}{}/suffix/address?suffix=...", addr, config.api_base_url());
    tracing::info!("📊 Suffix Status API: http://{}{}/suffix/status", addr, config.api_base_url());
    tracing::info!("🏷️  Configured suffixes: {:?}", config.suffix_generator.suffixes);
    tracing::info!("❤️  Health Check: http://{}/health", addr);

    let http_addr: std::net::SocketAddr = addr.parse()?;

    if config.server.ssl_enabled {
        // Load TLS certificate/key
        let tls_config = RustlsConfig::from_pem_file(
            &config.server.ssl_cert_path,
            &config.server.ssl_key_path,
        )
        .await
        .map_err(|e| anyhow::anyhow!("Failed to load SSL certificate: {}", e))?;

        let https_addr: std::net::SocketAddr = config.ssl_server_address().parse()?;
        tracing::info!("🔒 HTTPS Listening on: https://{}", https_addr);

        // HTTP and HTTPS share the same app (Router is Clone); both servers run concurrently
        let http_svc = app
            .clone()
            .into_make_service_with_connect_info::<std::net::SocketAddr>();
        let https_svc = app.into_make_service_with_connect_info::<std::net::SocketAddr>();

        let http_server = axum_server::bind(http_addr).serve(http_svc);
        let https_server = axum_server::bind_rustls(https_addr, tls_config).serve(https_svc);

        // Exit the process if either listener stops or errors
        tokio::try_join!(
            async { http_server.await.map_err(anyhow::Error::from) },
            async { https_server.await.map_err(anyhow::Error::from) },
        )?;
    } else {
        let http_svc = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
        axum_server::bind(http_addr).serve(http_svc).await?;
    }

    Ok(())
}

fn init_logging(level: &str) {
    let log_level = match level.to_lowercase().as_str() {
        "trace" => tracing::Level::TRACE,
        "debug" => tracing::Level::DEBUG,
        "info" => tracing::Level::INFO,
        "warn" => tracing::Level::WARN,
        "error" => tracing::Level::ERROR,
        _ => tracing::Level::INFO,
    };

    tracing_subscriber::fmt()
        .with_max_level(log_level)
        .with_target(false)
        .with_thread_ids(true)
        .with_line_number(true)
        .init();
}