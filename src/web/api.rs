//! The console's read-only JSON routes besides the stream: one message with its receipts, and one
//! thread (spec section 12). camelCase fields, and errors as `application/problem+json` with a
//! stable `code`: an id nobody has is a 404, never an empty answer.
//!
//! The operator sees everything, so nothing here filters by who may read what. How far a message
//! got with each member is [`delivery::receipts_of`], the same rule an author's `read` uses.
//! Nothing here carries a token.

use std::sync::Arc;

use anyhow::Result;
use axum::extract::{Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::app::AppState;
use crate::delivery::{self, Acknowledgement, Receipt};
use crate::message::{self, Message};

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
