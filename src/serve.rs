//! `choreograph serve`: the HTTP server.

use anyhow::{Context, Result};
use axum::Router;
use axum::routing::get;
use tokio::net::TcpListener;

use crate::config::Config;
use crate::db;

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
    axum::serve(listener, router())
        .with_graceful_shutdown(async {
            // If the signal can't be watched, run until killed rather than stop at once.
            if tokio::signal::ctrl_c().await.is_err() {
                std::future::pending::<()>().await;
            }
            tracing::info!("shutting down");
        })
        .await
        .context("serving")?;
    pool.close().await;
    Ok(())
}

fn router() -> Router {
    Router::new().route("/health", get(|| async { "ok" }))
}
