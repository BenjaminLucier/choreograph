//! `GET /api/events`: Server-Sent Events. A snapshot, then each event as it happens, with the
//! overview refreshed after the events that change it and every half minute (members drop out of
//! "active" without anything happening).
//!
//! The stream ends when the server shuts down. A watcher that falls too far behind starts again
//! from a fresh snapshot. No frame carries a token.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use axum::response::sse::{Event as Frame, KeepAlive, Sse};
use futures_util::stream::{self, Stream};
use jiff::Timestamp;
use serde::Serialize;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::{Interval, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use super::overview::{self, Overview};
use crate::app::AppState;
use crate::events::Event;
use crate::{member, message, status};

/// How many of the latest messages the snapshot holds.
const SNAPSHOT_MESSAGES: i64 = 200;

/// How often the overview is sent when nothing else would.
const REFRESH: Duration = Duration::from_secs(30);

/// A member as the console first sees them. No token, and no hash of one.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(super) struct MemberView {
    pub(super) id: String,
    pub(super) name: Option<String>,
    pub(super) authority: bool,
    #[cfg_attr(test, ts(type = "string | null"))]
    pub(super) last_seen: Option<Timestamp>,
    pub(super) status: Vec<String>,
}

/// What the stream says besides the board's own [`Event`]s.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum Update {
    /// Everything the console needs to draw itself: sent first, and again after a watcher fell
    /// behind.
    Snapshot {
        members: Vec<MemberView>,
        overview: Overview,
        /// Newest first, private ones included.
        messages: Vec<message::Message>,
    },
    /// The numbers in the strip, as they are now.
    Overview { overview: Overview },
}

async fn snapshot(app: &AppState) -> Result<Update> {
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
    let overview = overview::read(&mut conn, app.clock.now()).await?;
    let messages = message::everything(&mut conn, SNAPSHOT_MESSAGES).await?;
    Ok(Update::Snapshot {
        members,
        overview,
        messages,
    })
}

async fn overview_update(app: &AppState) -> Result<Update> {
    let mut conn = app.pool.acquire().await.context("opening a connection")?;
    let overview = overview::read(&mut conn, app.clock.now()).await?;
    Ok(Update::Overview { overview })
}

/// Whether an event can change the strip's numbers.
fn changes_overview(event: &Event) -> bool {
    matches!(
        event,
        Event::Member { .. } | Event::Message(_) | Event::Acknowledged { .. }
    )
}

/// What the stream does next.
enum Next {
    Snapshot,
    /// The overview, now: the last event may have changed it.
    Overview,
    /// Wait for whatever comes first.
    Wait,
}

struct Watch {
    app: Arc<AppState>,
    receiver: Receiver<Event>,
    shutdown: CancellationToken,
    refresh: Interval,
    next: Next,
}

/// The stream: a snapshot, then each event. It ends when the server shuts down.
pub(super) fn events(
    app: Arc<AppState>,
    shutdown: CancellationToken,
) -> Sse<impl Stream<Item = Result<Frame, Infallible>>> {
    // Listening before the snapshot is read, so nothing that happens meanwhile is missed; the
    // console keys everything by id, so what comes twice is harmless.
    let receiver = app.events.subscribe();
    let mut refresh = tokio::time::interval_at(tokio::time::Instant::now() + REFRESH, REFRESH);
    refresh.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let watch = Watch {
        app,
        receiver,
        shutdown,
        refresh,
        next: Next::Snapshot,
    };
    let stream = stream::unfold(watch, |mut watch| async move {
        let data = watch.step().await?;
        Some((Ok(Frame::default().data(data)), watch))
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

impl Watch {
    /// The next frame's data; `None` ends the stream.
    async fn step(&mut self) -> Option<String> {
        match std::mem::replace(&mut self.next, Next::Wait) {
            Next::Snapshot => update_data(snapshot(&self.app).await),
            Next::Overview => update_data(overview_update(&self.app).await),
            Next::Wait => {
                tokio::select! {
                    () = self.shutdown.cancelled() => None,
                    _ = self.refresh.tick() => {
                        update_data(overview_update(&self.app).await)
                    }
                    heard = self.receiver.recv() => match heard {
                        Ok(event) => {
                            if changes_overview(&event) {
                                self.next = Next::Overview;
                            }
                            serde_json::to_string(&event).ok()
                        }
                        // Told too late to catch up: start again from what is now true.
                        Err(RecvError::Lagged(_)) => {
                            update_data(snapshot(&self.app).await)
                        }
                        Err(RecvError::Closed) => None,
                    },
                }
            }
        }
    }
}

fn update_data(update: Result<Update>) -> Option<String> {
    match update {
        Ok(update) => serde_json::to_string(&update).ok(),
        Err(error) => {
            tracing::error!(error = %format!("{error:#}"), "couldn't make the console's update");
            None
        }
    }
}
