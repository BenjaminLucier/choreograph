//! `choreography serve`: the HTTP server.

use std::sync::Arc;

use anyhow::{Context, Result};
use axum::Router;
use axum::middleware::from_fn_with_state;
use axum::routing::get;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::app::AppState;
use crate::clock::Clock;
use crate::config::Config;
use crate::{auth, db, mcp, retention};

/// Serves until Ctrl-C, then finishes the requests in flight.
pub(crate) async fn run(config: &Config) -> Result<()> {
    // Opens (and creates, and migrates) the database first, so a bad path or a newer file fails
    // here and not on the first request.
    let pool = db::open(&config.db).await?;
    let listener = TcpListener::bind(config.addr)
        .await
        .with_context(|| format!("listening on {}", config.addr))?;
    let addr = listener
        .local_addr()
        .context("reading the listening address")?;
    tracing::info!(%addr, "listening");
    let app = Arc::new(AppState::new(pool.clone(), Clock::System, config));
    let streams = CancellationToken::new();
    // Removes what has aged out; none with `forever`. Stopped by the same signal as the streams.
    let retention = retention::start(
        pool.clone(),
        Clock::System,
        config.retention,
        streams.clone(),
    );
    axum::serve(listener, router(app, streams.clone()))
        .with_graceful_shutdown(async move {
            // If the signal can't be watched, run until killed rather than stop at once.
            if tokio::signal::ctrl_c().await.is_err() {
                std::future::pending::<()>().await;
            }
            tracing::info!("shutting down");
            // An agent listening on an open stream would otherwise keep the shutdown waiting.
            streams.cancel();
        })
        .await
        .context("serving")?;
    // A pass in the middle of a batch finishes it before the database closes.
    if let Some(retention) = retention {
        retention.await.context("stopping the retention task")?;
    }
    pool.close().await;
    Ok(())
}

fn router(app: Arc<AppState>, streams: CancellationToken) -> Router {
    let mcp = Router::new()
        .route_service("/mcp", mcp::service(Arc::clone(&app), streams))
        .layer(from_fn_with_state(app, auth::bearer));
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .merge(mcp)
}
