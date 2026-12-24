mod game;
mod net;
mod protocol;

use std::future::IntoFuture;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Context;
use axum::Router;
use axum::routing::get;
use axum::serve::ListenerExt;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::game::{Director, GameHandle, WorldConfig, saves};
use crate::protocol::PlayerId;

#[derive(Clone)]
pub struct AppState {
    game: GameHandle,
    next_player_id: Arc<AtomicU32>,
    /// One permit per open WebSocket, so a flood of sockets can't pile up.
    sockets: Arc<Semaphore>,
    /// Extra page origins allowed to open the WebSocket (`ALLOWED_ORIGINS`).
    allowed_origins: Arc<[String]>,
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
    /// `FIELD_SEED`, default from the clock. Lays out the first asteroid belt.
    seed: u64,
    /// `QUOTA_SCALE`, default 1. Multiplies every amount on the departure board.
    quota_scale: f64,
    /// `CAMPAIGN_SAVE`, default `saves/campaign.json`. The file the expedition
    /// is saved in.
    save: PathBuf,
    /// `FAULT_DRILL`, default none. Plants these faults in each tug, one after
    /// another, in place of the random ones: see `Director::drill`.
    drill: Option<Director>,
    /// `ALLOWED_ORIGINS`, comma-separated, default none. Origins (like
    /// `https://play.example`) of pages hosted elsewhere that may connect.
    /// The server's own host and loopback origins are always allowed.
    allowed_origins: Vec<String>,
}

impl Config {
    fn from_env() -> anyhow::Result<Self> {
        let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
        let static_dir = std::env::var("STATIC_DIR").unwrap_or_else(|_| "client/dist".into());
        let save = std::env::var("CAMPAIGN_SAVE").unwrap_or_else(|_| "saves/campaign.json".into());
        let seed = match std::env::var("FIELD_SEED") {
            Ok(seed) => seed.parse().with_context(|| format!("invalid FIELD_SEED {seed:?}"))?,
            Err(_) => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
        };
        let quota_scale = match std::env::var("QUOTA_SCALE") {
            Ok(scale) => scale
                .parse::<f64>()
                .ok()
                .filter(|s| s.is_finite() && *s > 0.0)
                .with_context(|| format!("invalid QUOTA_SCALE {scale:?}; want a number above 0"))?,
            Err(_) => 1.0,
        };
        let drill = match std::env::var("FAULT_DRILL") {
            Ok(text) => Some(Director::drill(&text).map_err(anyhow::Error::msg).context("invalid FAULT_DRILL")?),
            Err(_) => None,
        };
        let allowed_origins = std::env::var("ALLOWED_ORIGINS")
            .map(|list| list.split(',').map(str::trim).filter(|o| !o.is_empty()).map(str::to_owned).collect())
            .unwrap_or_default();
        Ok(Self {
            allowed_origins,
            addr: addr.parse().with_context(|| format!("invalid BIND_ADDR {addr:?}"))?,
            static_dir: static_dir.into(),
            save: save.into(),
            seed,
            quota_scale,
            drill,
        })
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "server=debug,tower_http=info".into()))
        .init();

    let config = Config::from_env()?;
    // Before the save is touched: a second server on the same port stops here.
    let listener = TcpListener::bind(config.addr).await.with_context(|| format!("binding {}", config.addr))?;
    let (saved, saving) = saves::open(config.save)?;
    let (saver, writer) = saving.unzip();
    let world = WorldConfig { seed: config.seed, quota_scale: config.quota_scale };
    let (game, mut game_task) = game::spawn(world, config.drill, saved, saver);
    let state = AppState {
        game,
        next_player_id: Arc::new(AtomicU32::new(1)),
        sockets: Arc::new(Semaphore::new(net::MAX_SOCKETS)),
        allowed_origins: config.allowed_origins.into(),
    };

    let app = Router::new()
        .route("/ws", get(net::upgrade))
        .route("/health", get(|| async { "ok" }))
        .fallback_service(ServeDir::new(&config.static_dir))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    info!("listening on http://{} (serving client from {})", listener.local_addr()?, config.static_dir.display());

    // Snapshots are smaller than a TCP segment; without TCP_NODELAY one can
    // wait on the client's delayed ACK of the last, adding jitter.
    let listener = listener.tap_io(|tcp| {
        if let Err(err) = tcp.set_nodelay(true) {
            warn!(%err, "couldn't set TCP_NODELAY");
        }
    });
    let server = axum::serve(listener, app).with_graceful_shutdown(shutdown_signal());
    let result = tokio::select! {
        result = server.into_future() => result.map_err(anyhow::Error::from),
        // The loop never returns on its own, so this means it panicked. Exit
        // rather than keep accepting players into a world that's gone.
        result = &mut game_task => Err(anyhow::anyhow!("game loop stopped: {result:?}")),
    };
    // The loop holds the save writer's queue, so it has to go before the
    // writer finishes what it was handed.
    game_task.abort();
    if !game_task.is_finished() {
        let _ = game_task.await;
    }
    if let Some(writer) = writer {
        writer.finish();
    }
    result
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
