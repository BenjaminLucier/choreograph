//! `choreography serve`: the HTTP server.

use std::net::SocketAddr;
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
use crate::{auth, db, mcp, retention, web};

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
    if web::serves(addr.ip()) {
        tracing::info!("web page at http://{addr}/");
    } else {
        tracing::info!("not bound to a loopback address: only /mcp is served, with no web page");
    }
    let router = router(app, streams.clone(), web::serves(addr.ip()));
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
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

/// The routes. The web page is only part of them when the server is bound to a loopback address
/// (`web_page`, from [`web::serves`]); elsewhere it is absent, not merely refused.
fn router(app: Arc<AppState>, streams: CancellationToken, web_page: bool) -> Router {
    let mcp = Router::new()
        .route_service("/mcp", mcp::service(Arc::clone(&app), streams.clone()))
        // Only `/mcp` asks for a token: an unknown path is a plain 404, not a 401.
        .route_layer(from_fn_with_state(Arc::clone(&app), auth::bearer));
    let router = Router::new()
        .route("/health", get(|| async { "ok" }))
        .merge(mcp);
    if web_page {
        router.merge(web::routes(app, streams))
    } else {
        router
    }
}
