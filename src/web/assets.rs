//! The console's files: the build of `web/` (`web/dist`), embedded in the binary.
//!
//! A release build holds the files; a debug build reads them from `web/dist` on every request, so
//! `vite build --watch` and a reload are enough while working on the console. `web/dist` is
//! committed, so building the binary never needs Node.
//!
//! What a request gets:
//!
//! - A file in `assets/` has a hash in its name, so it is cached for a year and never revalidated.
//! - Any other file (`theme.js`, the icon) is revalidated: `no-cache` and an `ETag` from the file's
//!   SHA-256, answered `304` while it matches.
//! - `index.html` is `no-store`, and is what every page path gets (`/members/m_7c2k3d`,
//!   `/`), so a reload or a bookmark opens the console where it was. A path that looks like a file
//!   (it has an extension) and isn't one is a 404, so a missing script is never answered with
//!   HTML.
//! - `/api/`, `/mcp` and `/health` are never pages.
//!
//! Every response carries the content security policy: only the console's own scripts, styles and
//! connections, with no `unsafe-inline`.

use std::fmt::Write as _;

use axum::http::header::{
    ALLOW, CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, ETAG, IF_NONE_MATCH,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::{EmbeddedFile, RustEmbed};

/// The files `vite build` wrote.
#[derive(RustEmbed)]
#[folder = "web/dist/"]
struct Dist;

/// What a console page may load: itself, and no more. Scripts and styles are files of its own, so
/// nothing is inline; the stream comes from the same origin.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
                      connect-src 'self'; img-src 'self' data:; font-src 'self'; \
                      base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// The page every page path gets.
const INDEX: &str = "index.html";

/// A year, which is as long as a cache may be told to keep a file.
const IMMUTABLE: &str = "public, max-age=31536000, immutable";

/// Answers any path no route took: a file of the build, or `index.html`.
pub(super) async fn serve(method: Method, uri: Uri, headers: HeaderMap) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return (
            StatusCode::METHOD_NOT_ALLOWED,
            [(ALLOW, HeaderValue::from_static("GET, HEAD"))],
        )
            .into_response();
    }
    let path = uri.path();
    if ["/api", "/mcp", "/health"]
        .iter()
        .any(|prefix| is_under(path, prefix))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let name = match path.trim_start_matches('/') {
        "" => INDEX,
        name => name,
    };
    if let Some(file) = Dist::get(name) {
        return respond(name, file, &headers);
    }
    if looks_like_file(name) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match Dist::get(INDEX) {
        Some(file) => respond(INDEX, file, &headers),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Whether `path` is `prefix` or something below it: `/api` and `/api/x`, not `/apiary`.
fn is_under(path: &str, prefix: &str) -> bool {
    path.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Whether the last segment has an extension: `/assets/app.js`, not `/members/m_7c2k3d`.
fn looks_like_file(name: &str) -> bool {
    name.rsplit('/')
        .next()
        .is_some_and(|last| last.contains('.'))
}

fn respond(name: &str, file: EmbeddedFile, request: &HeaderMap) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type(name)));
    headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static(POLICY));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    if name == INDEX {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return (headers, file.data).into_response();
    }
    let cache = if name.starts_with("assets/") {
        IMMUTABLE
    } else {
        "no-cache"
    };
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(cache));
    let etag = etag(&file);
    let unchanged = request
        .get(IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.split(',').any(|candidate| candidate.trim() == etag));
    if let Ok(value) = HeaderValue::from_str(&etag) {
        headers.insert(ETAG, value);
    }
    if unchanged {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    (headers, file.data).into_response()
}

/// The file's SHA-256 in hex, quoted: a strong validator.
fn etag(file: &EmbeddedFile) -> String {
    let mut etag = String::with_capacity(66);
    etag.push('"');
    for byte in file.metadata.sha256_hash() {
        let _ = write!(etag, "{byte:02x}");
    }
    etag.push('"');
    etag
}

fn content_type(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::{content_type, is_under, looks_like_file};

    #[test]
    fn a_prefix_matches_itself_and_what_is_below_it_but_not_a_longer_name() {
        assert!(is_under("/api", "/api"));
        assert!(is_under("/api/events", "/api"));
        assert!(!is_under("/apiary", "/api"));
        assert!(!is_under("/members/api", "/api"));
    }

    #[test]
    fn a_path_with_an_extension_is_a_file_and_any_other_is_a_page() {
        assert!(looks_like_file("assets/app-1a2b3c.js"));
        assert!(looks_like_file("theme.js"));
        assert!(!looks_like_file("members/m_7c2k3d"));
        assert!(!looks_like_file("threads/msg_7c2k3d4f5g"));
    }

    #[test]
    fn files_are_served_with_the_type_their_extension_names() {
        assert_eq!(content_type("index.html"), "text/html; charset=utf-8");
        assert_eq!(
            content_type("assets/app-1a2b3c.js"),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(content_type("assets/app.css"), "text/css; charset=utf-8");
        assert_eq!(content_type("favicon.svg"), "image/svg+xml");
        assert_eq!(content_type("unknown.bin"), "application/octet-stream");
    }
}
