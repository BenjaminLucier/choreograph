//! The operator console: a live, read-only view of the board (spec section 12).
//!
//! It sees everything, private groups included, and has no sign-in, so it is only served to the
//! operator's own machine, by two rules that both must hold:
//!
//! 1. [`serves`]: the routes exist only when `serve` is bound to a loopback address. Bound to
//!    `0.0.0.0` or any other address, `/`, its pages and `/api/` aren't there (404) and only
//!    `/mcp` and `/health` are served.
//! 2. [`permitted`]: each request must come from a loopback peer (read from the connection, never
//!    from a header) and carry a loopback `Host` (`localhost`, `127.0.0.1`, `[::1]`), which stops a
//!    web page in the operator's browser from reading the board through DNS rebinding. Anything
//!    else is answered 404, as if the console didn't exist.
//!
//! A reverse proxy on the same machine connects from loopback, so it would pass rule 2: don't put
//! one in front of a board with the console on.
//!
//! The console is a Solid app built into `web/dist` and embedded by [`assets`]; what it shows
//! reaches it through [`stream`]: a snapshot first, then each event as it happens. A member's
//! token is never part of either.

mod api;
mod assets;
mod overview;
mod stream;
#[cfg(test)]
mod types;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::Router;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::StatusCode;
use axum::http::header::HOST;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use tokio_util::sync::CancellationToken;

use crate::app::AppState;

/// Whether the console is served at all when `serve` is bound to `bound`.
pub(crate) fn serves(bound: IpAddr) -> bool {
    bound.to_canonical().is_loopback()
}

/// Whether a request from `peer` with this `Host` header may see the console.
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

/// The console's routes, behind the loopback rule: `/api/events`, `/api/messages`,
/// `/api/messages/{id}`,
/// `/api/threads`, `/api/threads/{id}`, `/api/members/{id}`, the files in `web/dist`, and
/// `index.html` for any other page path, so a reload on `/members/m_7c2k3d` works.
pub(crate) fn routes(app: Arc<AppState>, streams: CancellationToken) -> Router {
    let events = get(move |State(app): State<Arc<AppState>>| {
        let streams = streams.clone();
        async move { stream::events(app, streams) }
    });
    guarded(
        Router::new()
            .route("/api/events", events)
            .route("/api/messages", get(api::messages))
            .route("/api/messages/{id}", get(api::message))
            .route("/api/threads", get(api::threads))
            .route("/api/threads/{id}", get(api::thread))
            .route("/api/members/{id}", get(api::member))
            // Nothing else under `/api/` yet: a 404, never the page.
            .route("/api/{*rest}", any(|| async { StatusCode::NOT_FOUND }))
            .fallback(assets::serve)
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

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

    use axum::Router;
    use axum::body::Body;
    use axum::extract::ConnectInfo;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use tower::ServiceExt as _;

    use super::{guarded, loopback_host, permitted, serves};

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn the_console_is_only_served_when_bound_to_a_loopback_address() {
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
}
