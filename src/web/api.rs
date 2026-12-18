//! The console's read-only JSON routes besides the stream: one message with its receipts, one
//! thread, and one member (spec section 12). camelCase fields, and errors as
//! `application/problem+json` with a stable `code`: an id nobody has is a 404, never an empty
//! answer.
//!
//! The operator sees everything, so nothing here filters by who may read what. How far a message
//! got with each member is [`delivery::receipts_of`], the same rule an author's `read` uses.
//! Nothing here carries a token.

use std::sync::Arc;

use std::collections::BTreeMap;

use anyhow::Result;
use axum::extract::{Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::Connection as _;

use crate::app::AppState;
use crate::delivery::{self, Acknowledgement, Receipt};
use crate::message::{self, Message};
use crate::{follow, member, status};

/// How many pending and sent messages a member shows; the rest are a count.
const MEMBER_MESSAGES: i64 = 50;

/// A message in full, as the inspector shows it.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(super) struct MessageDetail {
    /// The compact message, which has the recipients (`to`), `replyTo` and `thread`.
    #[serde(flatten)]
    message: Message,
    /// The full text; `null` when the message has only its `short`.
    full: Option<String>,
    /// How far the message got with each member it was for, in the order of their ids. Empty for
    /// a public message nobody was addressed in.
    receipts: Vec<Receipt>,
}

/// A message in a thread, with who acknowledged it.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(super) struct ThreadMessage {
    #[serde(flatten)]
    message: Message,
    /// In the order they were made.
    acknowledgements: Vec<Acknowledgement>,
}

/// Every message of a thread.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(super) struct Thread {
    /// The root's id.
    id: String,
    /// Oldest first, by the order they were stored in.
    messages: Vec<ThreadMessage>,
}

/// What a member's inbox holds, counted without changing it: unlike the `inbox` its own responses
/// carry, looking marks nothing seen.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(super) struct InboxCounts {
    /// Messages for the member that no response of its has carried yet.
    new: i64,
    /// Messages for the member it has not acknowledged; the member's `pending` list holds the
    /// newest of them.
    pending: i64,
    /// For each followed tag with any, the public messages since the member's last `read`.
    following: BTreeMap<String, i64>,
}

/// One member as the inspector shows it. No token, and no hash of one.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(super) struct MemberDetail {
    id: String,
    name: Option<String>,
    authority: bool,
    #[cfg_attr(test, ts(type = "string | null"))]
    last_seen: Option<Timestamp>,
    status: Vec<String>,
    /// The tags it follows, in order.
    follows: Vec<String>,
    inbox: InboxCounts,
    /// Messages for it it has not acknowledged, newest first, at most the first 50 of
    /// `inbox.pending`.
    pending: Vec<Message>,
    /// What it sent, private ones included, newest first, at most 50.
    sent: Vec<Message>,
}

/// An RFC 9457 problem. Clients match on `code`, never on `title` or `detail`.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(super) struct Problem {
    #[serde(rename = "type")]
    #[cfg_attr(test, ts(rename = "type"))]
    kind: String,
    title: &'static str,
    status: u16,
    detail: Option<String>,
    code: &'static str,
}

/// What a route can answer instead of its value.
pub(super) enum ApiError {
    NotFound {
        code: &'static str,
        title: &'static str,
        detail: String,
    },
    Internal(anyhow::Error),
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        Self::Internal(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, problem) = match self {
            Self::NotFound {
                code,
                title,
                detail,
            } => (
                StatusCode::NOT_FOUND,
                Problem {
                    kind: format!("/problems/{code}"),
                    title,
                    status: 404,
                    detail: Some(detail),
                    code,
                },
            ),
            Self::Internal(error) => {
                tracing::error!(error = %format!("{error:#}"), "the console's API failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Problem {
                        kind: "/problems/internal".to_owned(),
                        title: "Something went wrong",
                        status: 500,
                        detail: None,
                        code: "internal",
                    },
                )
            }
        };
        body(status, "application/problem+json", &problem)
    }
}

/// `value` as a JSON body. Never cached: the board changes.
fn body<T: Serialize>(status: StatusCode, content_type: &'static str, value: &T) -> Response {
    match serde_json::to_vec(value) {
        Ok(bytes) => (
            status,
            [
                (CONTENT_TYPE, HeaderValue::from_static(content_type)),
                (CACHE_CONTROL, HeaderValue::from_static("no-store")),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn json<T: Serialize>(value: &T) -> Response {
    body(StatusCode::OK, "application/json", value)
}

/// `GET /api/messages/{id}`.
pub(super) async fn message(
    State(app): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let mut conn = app.pool.acquire().await.map_err(anyhow::Error::from)?;
    let Some((message, full)) = message::operator_view(&mut conn, &id).await? else {
        return Err(ApiError::NotFound {
            code: "message_not_found",
            title: "No such message",
            detail: format!("there is no message {id}; retention may have removed it"),
        });
    };
    let receipts = delivery::receipts_of(&mut conn, None, std::slice::from_ref(&id))
        .await?
        .remove(&id)
        .unwrap_or_default();
    Ok(json(&MessageDetail {
        message,
        full,
        receipts,
    }))
}

/// `GET /api/threads/{id}`.
pub(super) async fn thread(
    State(app): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let mut conn = app.pool.acquire().await.map_err(anyhow::Error::from)?;
    let messages = message::thread(&mut conn, &id).await?;
    if messages.is_empty() {
        return Err(ApiError::NotFound {
            code: "thread_not_found",
            title: "No such thread",
            detail: format!("there is no thread {id}; retention may have removed it"),
        });
    }
    let mut acknowledgements = delivery::thread_acknowledgements(&mut conn, &id).await?;
    let messages = messages
        .into_iter()
        .map(|message| ThreadMessage {
            acknowledgements: acknowledgements.remove(&message.id).unwrap_or_default(),
            message,
        })
        .collect();
    Ok(json(&Thread { id, messages }))
}

/// `GET /api/members/{id}`.
pub(super) async fn member(
    State(app): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let mut conn = app.pool.acquire().await.map_err(anyhow::Error::from)?;
    // One transaction, so what is counted and what is listed are the same moment.
    let mut tx = conn.begin().await.map_err(anyhow::Error::from)?;
    let Some(found) = member::get(&mut tx, &id).await? else {
        return Err(ApiError::NotFound {
            code: "member_not_found",
            title: "No such member",
            detail: format!("there is no member {id}; it may have been removed"),
        });
    };
    let inbox = InboxCounts {
        new: delivery::unseen_count(&mut tx, &id).await?,
        pending: delivery::pending_count(&mut tx, &id).await?,
        following: delivery::following_counts(&mut tx, &id).await?,
    };
    let detail = MemberDetail {
        status: status::of(&mut tx, &id).await?,
        follows: follow::of(&mut tx, &id).await?,
        pending: message::pending_newest(&mut tx, &id, MEMBER_MESSAGES).await?,
        sent: message::sent_by(&mut tx, &id, MEMBER_MESSAGES).await?,
        inbox,
        id: found.id,
        name: found.name,
        authority: found.authority,
        last_seen: found.last_seen,
    };
    Ok(json(&detail))
}
