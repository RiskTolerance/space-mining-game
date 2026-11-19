mod game;
mod net;
mod protocol;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Context;
use axum::Router;
use axum::routing::get;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::game::GameHandle;
use crate::protocol::PlayerId;

#[derive(Clone)]
pub struct AppState {
    game: GameHandle,
    next_player_id: Arc<AtomicU32>,
}

impl AppState {
    fn next_player_id(&self) -> PlayerId {
        PlayerId(self.next_player_id.fetch_add(1, Ordering::Relaxed))
    }
}

struct Config {
    /// `BIND_ADDR`, default `127.0.0.1:3000`.
    addr: SocketAddr,
    /// `STATIC_DIR`, default `client/dist`. The built client, served at `/`.
    static_dir: PathBuf,
}

impl Config {
    fn from_env() -> anyhow::Result<Self> {
        let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
        let static_dir = std::env::var("STATIC_DIR").unwrap_or_else(|_| "client/dist".into());
        Ok(Self {
            addr: addr.parse().with_context(|| format!("invalid BIND_ADDR {addr:?}"))?,
            static_dir: static_dir.into(),
        })
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "server=debug,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env()?;
    let state = AppState { game: game::spawn(), next_player_id: Arc::new(AtomicU32::new(1)) };

    let app = Router::new()
        .route("/ws", get(net::upgrade))
        .route("/health", get(|| async { "ok" }))
        .fallback_service(ServeDir::new(&config.static_dir))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let listener = TcpListener::bind(config.addr)
        .await
        .with_context(|| format!("binding {}", config.addr))?;
    info!(
        "listening on http://{} (serving client from {})",
        listener.local_addr()?,
        config.static_dir.display()
    );

    axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.expect("install Ctrl+C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    info!("shutting down");
}
