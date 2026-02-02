//! Vane backend — Axum entry point, router, and app state.
//!
//! Run with `cargo run`. Ensure `DATABASE_URL` is set (e.g. `sqlite:data/vane.db`)
//! and migrations are applied on first boot. Ollama service placeholder is wired
//! via `AppState::ollama_client` (localhost:11434).

use axum::{
    extract::DefaultBodyLimit,
    routing::{delete, get, patch, post},
    Router,
};
use std::net::SocketAddr;
use std::str::FromStr;
use tower_http::cors::{Any, CorsLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod handlers;
mod models;
mod services;

use services::ollama::OllamaClient;

#[derive(Clone)]
pub struct AppState {
    /// SQLite pool for wardrobe CRUD (handlers will use this).
    pub db: sqlx::SqlitePool,
    /// Ollama service: stylist will use this to get "Outfit of the Day" from local LLM.
    pub ollama_client: OllamaClient,
    /// Directory for uploaded garment images (e.g. data/uploads).
    pub upload_dir: std::path::PathBuf,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "vane_backend=debug,tower_http=debug".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite:data/vane.db".to_string());
    let database_url = normalize_sqlite_url(&database_url);
    let ollama_host = std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://localhost:11434".to_string());

    // Ensure parent dir exists so SQLite can create the file
    let fs_path = if let Some(path) = database_url.strip_prefix("sqlite:") {
        if path.starts_with("//") {
            std::path::Path::new(path).to_path_buf() // e.g. //tmp/vane.db -> /tmp/vane.db on Unix
        } else {
            std::path::Path::new(path).to_path_buf()
        }
    } else {
        std::path::PathBuf::new()
    };
    if !fs_path.as_os_str().is_empty() && fs_path != std::path::Path::new(":memory:") {
        if let Some(parent) = fs_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
    }

    let opts = sqlx::sqlite::SqliteConnectOptions::from_str(&database_url)?
        .create_if_missing(true);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(opts)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let upload_dir = std::env::var("UPLOAD_DIR").unwrap_or_else(|_| "data/uploads".to_string());
    let upload_dir = std::path::PathBuf::from(&upload_dir);
    std::fs::create_dir_all(&upload_dir)
        .map_err(|e| format!("failed to create upload dir: {}", e))?;

    let ollama_client = OllamaClient::new(&ollama_host);
    let state = AppState {
        db: pool,
        ollama_client,
        upload_dir,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/clothing", get(handlers::clothing::list).post(handlers::clothing::create))
        .route(
            "/clothing/:id",
            get(handlers::clothing::get)
                .patch(handlers::clothing::update)
                .delete(handlers::clothing::delete),
        )
        .route("/suggest_outfit", post(handlers::stylist::suggest_outfit))
        .route("/weather", get(handlers::weather::get_weather))
        .route(
            "/uploads",
            post(handlers::uploads::upload).layer(DefaultBodyLimit::max(10 * 1024 * 1024)),
        )
        .route("/uploads/:filename", get(handlers::uploads::serve))
        .layer(cors)
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    tracing::info!("Vane backend listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

/// Normalize SQLite URL: sqlite:/absolute/path -> sqlite:///absolute/path
/// (SQLx expects three slashes for absolute file paths.)
fn normalize_sqlite_url(url: &str) -> String {
    let url = url.trim();
    if let Some(path) = url.strip_prefix("sqlite:") {
        if path.starts_with("/") && !path.starts_with("//") {
            return format!("sqlite://{}", path);
        }
    }
    url.to_string()
}

/// Health check for load balancers and dev tooling.
async fn health_check() -> &'static str {
    "ok"
}
