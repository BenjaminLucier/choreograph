//! The bearer-token layer in front of `/mcp`: who is asking.
//!
//! Every request carries `Authorization: Bearer <token>`. The layer hashes the token, finds the
//! member it belongs to, records that the member was just seen, and hands the member's id on as a
//! [`Caller`] in the request's extensions, where the tools read it. A request with no token, a
//! token nobody holds (one that was rotated or whose member was removed included), or a
//! malformed header is refused with 401 before anything else runs. The token is never logged.

use std::sync::Arc;

use anyhow::Result;
use axum::extract::{Request, State};
use axum::http::header::{AUTHORIZATION, WWW_AUTHENTICATE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::app::AppState;
use crate::credential::Token;
use crate::events::Event;
use crate::member;

/// The member a request was made by, put in the request's extensions by [`bearer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Caller(pub(crate) String);

pub(crate) async fn bearer(
    State(app): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(token) = presented(request.headers()) else {
        tracing::warn!("refused a request without a bearer token");
        return unauthorized();
    };
    match authenticate(&app, &token).await {
        Ok(Some(caller)) => {
            request.extensions_mut().insert(caller);
            next.run(request).await
        }
        Ok(None) => {
            tracing::warn!("refused a request with a token no member holds");
            unauthorized()
        }
        Err(error) => {
            tracing::error!(error = %format!("{error:#}"), "couldn't check a token");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The token in `Authorization: Bearer <token>`. The scheme's case doesn't matter.
fn presented(headers: &HeaderMap) -> Option<Token> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then(|| Token::presented(token))
}

/// The member the token belongs to, seen just now. `None` when no member holds it.
async fn authenticate(app: &AppState, token: &Token) -> Result<Option<Caller>> {
    let mut conn = app.pool.acquire().await?;
    let Some(id) = member::id_for_token(&mut conn, token).await? else {
        return Ok(None);
    };
    // `false` means the member was removed between the two statements: treat it as unknown.
    let now = app.clock.now();
    if !member::touch(&mut conn, &id, now).await? {
        return Ok(None);
    }
    // Only read the member back when the operator console is watching.
    if app.events.watched()
        && let Some(member) = member::get(&mut conn, &id).await?
    {
        app.events.publish(Event::Member {
            id: member.id,
            name: member.name,
            authority: member.authority,
            last_seen: member.last_seen,
        });
    }
    Ok(Some(Caller(id)))
}

fn unauthorized() -> Response {
    let mut response = StatusCode::UNAUTHORIZED.into_response();
    response
        .headers_mut()
        .insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    response
}

#[cfg(test)]
mod tests {
    use axum::http::header::AUTHORIZATION;
    use axum::http::{HeaderMap, HeaderValue};

    use super::presented;

    fn headers(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_str(value).unwrap());
        headers
    }

    fn token(value: &str) -> Option<String> {
        presented(&headers(value)).map(|token| token.expose().to_owned())
    }

    #[test]
    fn the_token_is_what_follows_bearer_whatever_its_case() {
        assert_eq!(token("Bearer chg_abc").as_deref(), Some("chg_abc"));
        assert_eq!(token("bearer chg_abc").as_deref(), Some("chg_abc"));
        assert_eq!(token("BEARER  chg_abc ").as_deref(), Some("chg_abc"));
    }

    #[test]
    fn anything_else_is_no_token() {
        assert_eq!(token("Basic chg_abc"), None);
        assert_eq!(token("chg_abc"), None);
        assert_eq!(token("Bearer "), None);
        assert_eq!(token("Bearer"), None);
        assert!(presented(&HeaderMap::new()).is_none());
    }
}
