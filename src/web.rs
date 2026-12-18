//! The operator's web page: a live, read-only view of the board (spec sections 4 and 12).
//!
//! It sees everything, private groups included, and has no sign-in, so it is only served to the
//! operator's own machine, by two rules that both must hold:
//!
//! 1. [`serves`]: the routes exist only when `serve` is bound to a loopback address. Bound to
//!    `0.0.0.0` or any other address, `/`, `/events` and `/messages/{id}` aren't there (404) and
//!    only `/mcp` is served.
//! 2. [`permitted`]: each request must come from a loopback peer (read from the connection, never
//!    from a header) and carry a loopback `Host` (`localhost`, `127.0.0.1`, `[::1]`), which stops a
//!    web page in the operator's browser from reading the board through DNS rebinding. Anything
//!    else is answered 404, as if the page didn't exist.
//!
//! A reverse proxy on the same machine connects from loopback, so it would pass rule 2: don't put
//! one in front of a board with the page on.
//!
//! Every message and member the page shows reaches it through [`Event`]s: a snapshot first, then
//! each event as it happens. A member's token is never part of either.

use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::Router;
use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HOST};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event as Frame, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use futures_util::stream::{self, Stream};
use jiff::Timestamp;
use serde::Serialize;
use tokio::sync::broadcast::error::RecvError;
use tokio_util::sync::CancellationToken;

use crate::app::AppState;
use crate::events::Event;
use crate::{member, message, status};

/// The page, with its style and script inline: nothing else is fetched.
const PAGE: &str = include_str!("web/index.html");

/// How many of the latest messages the snapshot holds.
const SNAPSHOT_MESSAGES: i64 = 200;

/// What a page may load: itself, and no more. The script and style are inline; the stream and the
/// full texts come from the same origin.
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; \
                      connect-src 'self'; base-uri 'none'; form-action 'none'";

/// Whether the page is served at all when `serve` is bound to `bound`.
pub(crate) fn serves(bound: IpAddr) -> bool {
    bound.to_canonical().is_loopback()
}

/// Whether a request from `peer` with this `Host` header may see the page.
pub(crate) fn permitted(peer: IpAddr, host: Option<&str>) -> bool {
    peer.to_canonical().is_loopback() && host.is_some_and(loopback_host)
}

/// Whether a `Host` header names this machine: `localhost` (and `*.localhost`) or a loopback
/// address, with or without a port.
fn loopback_host(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or(rest, |(address, _)| address),
        None => match host.rsplit_once(':') {
            // Two colons or more is a bare IPv6 address, which has no port to cut off.
            Some((name, _)) if !name.contains(':') => name,
            _ => host,
        },
    };
    let name = name.to_ascii_lowercase();
    name == "localhost"
        || name.ends_with(".localhost")
        || name
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.to_canonical().is_loopback())
}

/// The page's routes, behind the loopback rule.
pub(crate) fn routes(app: Arc<AppState>, streams: CancellationToken) -> Router {
    let events = get(move |State(app): State<Arc<AppState>>| {
        let streams = streams.clone();
        async move { events(app, streams) }
    });
    guarded(
        Router::new()
            .route("/", get(page))
            .route("/events", events)
            .route("/messages/{id}", get(full))
            .with_state(app),
    )
}

/// `router` with every request checked against [`permitted`].
fn guarded(router: Router) -> Router {
    router.layer(middleware::from_fn(loopback_only))
}

async fn loopback_only(request: Request, next: Next) -> Response {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(peer)| peer.ip());
    let host = request
        .headers()
        .get(HOST)
        .and_then(|host| host.to_str().ok());
    match peer {
        Some(peer) if permitted(peer, host) => next.run(request).await,
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn page() -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static(POLICY));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    (headers, PAGE)
}

/// `{ "id": …, "full": … }`, for a message the operator opened.
async fn full(State(app): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let text = async {
        let mut conn = app.pool.acquire().await.context("opening a connection")?;
        message::operator_full(&mut conn, &id).await
    }
    .await;
    match text {
        Ok(Some(full)) => json(&serde_json::json!({ "id": id, "full": full })),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!(error = %format!("{error:#}"), "couldn't read a message for the page");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

fn json(value: &serde_json::Value) -> Response {
    (
        [(CONTENT_TYPE, HeaderValue::from_static("application/json"))],
        value.to_string(),
    )
        .into_response()
}

/// A member as the page first sees them. No token, and no hash of one.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MemberView {
    id: String,
    name: Option<String>,
    authority: bool,
    last_seen: Option<Timestamp>,
    status: Vec<String>,
}

/// Everything the page needs to draw itself: sent first, and again after a watcher fell behind.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename = "snapshot")]
struct Snapshot {
    members: Vec<MemberView>,
    /// Newest first, private ones included.
    messages: Vec<message::Message>,
}

async fn snapshot(app: &AppState) -> Result<Snapshot> {
    let mut conn = app.pool.acquire().await.context("opening a connection")?;
    let mut statuses = status::all(&mut conn).await?;
    let members = member::list(&mut conn)
        .await?
        .into_iter()
        .map(|member| MemberView {
            status: statuses.remove(&member.id).unwrap_or_default(),
            id: member.id,
            name: member.name,
            authority: member.authority,
            last_seen: member.last_seen,
        })
        .collect();
    let messages = message::everything(&mut conn, SNAPSHOT_MESSAGES).await?;
    Ok(Snapshot { members, messages })
}

/// The stream: a snapshot, then each event. It ends when the server shuts down.
fn events(
    app: Arc<AppState>,
    shutdown: CancellationToken,
) -> Sse<impl Stream<Item = Result<Frame, Infallible>>> {
    // Listening before the snapshot is read, so nothing that happens meanwhile is missed; the page
    // keys everything by id, so what comes twice is harmless.
    let receiver = app.events.subscribe();
    let stream = stream::unfold(
        (app, receiver, shutdown, true),
        |(app, mut receiver, shutdown, first)| async move {
            let data = if first {
                snapshot_data(&app).await?
            } else {
                let next = tokio::select! {
                    () = shutdown.cancelled() => return None,
                    next = receiver.recv() => next,
                };
                match next {
                    Ok(event) => event_data(&event)?,
                    // Told too late to catch up: start again from what is now true.
                    Err(RecvError::Lagged(_)) => snapshot_data(&app).await?,
                    Err(RecvError::Closed) => return None,
                }
            };
            Some((
                Ok(Frame::default().data(data)),
                (app, receiver, shutdown, false),
            ))
        },
    );
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn snapshot_data(app: &AppState) -> Option<String> {
    let snapshot = match snapshot(app).await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            tracing::error!(error = %format!("{error:#}"), "couldn't make the page's snapshot");
            return None;
        }
    };
    serde_json::to_string(&snapshot).ok()
}

fn event_data(event: &Event) -> Option<String> {
    serde_json::to_string(event).ok()
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

    use axum::Router;
    use axum::body::Body;
    use axum::extract::ConnectInfo;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use tower::ServiceExt as _;

    use super::{PAGE, guarded, loopback_host, permitted, serves};

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn the_page_is_only_served_when_bound_to_a_loopback_address() {
        assert!(serves(ip("127.0.0.1")));
        assert!(serves(ip("127.1.2.3")));
        assert!(serves(ip("::1")));
        assert!(serves(ip("::ffff:127.0.0.1")));
        assert!(!serves(ip("0.0.0.0")));
        assert!(!serves(ip("::")));
        assert!(!serves(ip("192.168.1.20")));
        assert!(!serves(ip("2001:db8::1")));
    }

    #[test]
    fn a_request_needs_a_loopback_peer_and_a_loopback_host() {
        let local = Ipv4Addr::LOCALHOST.into();
        assert!(permitted(local, Some("127.0.0.1:4790")));
        assert!(permitted(local, Some("localhost:4790")));
        assert!(permitted(Ipv6Addr::LOCALHOST.into(), Some("[::1]:4790")));
        // Another machine, whatever it calls itself.
        assert!(!permitted(ip("192.168.1.20"), Some("127.0.0.1:4790")));
        assert!(!permitted(ip("10.0.0.5"), Some("localhost")));
        // A page in the operator's browser reaching in through a name it controls.
        assert!(!permitted(local, Some("evil.example:4790")));
        assert!(!permitted(local, Some("127.0.0.1.evil.example")));
        assert!(!permitted(local, None));
    }

    #[test]
    fn host_headers_are_read_with_and_without_ports() {
        for host in [
            "localhost",
            "LOCALHOST:80",
            "a.localhost",
            "127.0.0.1",
            "[::1]",
            "[::1]:9",
            "::1",
        ] {
            assert!(loopback_host(host), "{host}");
        }
        for host in [
            "",
            "example.com",
            "localhost.evil.com:80",
            "192.168.0.1:4790",
            "[2001:db8::1]:80",
            "0.0.0.0",
        ] {
            assert!(!loopback_host(host), "{host}");
        }
    }

    async fn status_of(peer: &str, host: &str) -> StatusCode {
        let app = guarded(Router::new().route("/", get(|| async { "page" })));
        let mut request = Request::builder()
            .uri("/")
            .header("host", host)
            .body(Body::empty())
            .unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::new(ip(peer), 50_000)));
        app.oneshot(request).await.unwrap().status()
    }

    #[tokio::test]
    async fn the_guard_answers_a_loopback_peer_and_hides_the_page_from_any_other() {
        assert_eq!(
            status_of("127.0.0.1", "127.0.0.1:4790").await,
            StatusCode::OK
        );
        assert_eq!(status_of("::1", "localhost:4790").await, StatusCode::OK);
        assert_eq!(
            status_of("203.0.113.9", "127.0.0.1:4790").await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            status_of("127.0.0.1", "rebind.example").await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn a_request_with_no_known_peer_is_refused() {
        let app = guarded(Router::new().route("/", get(|| async { "page" })));
        let request = Request::builder()
            .uri("/")
            .header("host", "localhost")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            app.oneshot(request).await.unwrap().status(),
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn the_page_asks_nothing_of_the_network_but_its_own_origin() {
        for scheme in ["http://", "https://"] {
            assert!(!PAGE.contains(scheme), "the page mentions {scheme}");
        }
        for attribute in ["src=", "href=", "@import", "url("] {
            assert!(!PAGE.contains(attribute), "the page uses {attribute}");
        }
    }
}
