//! The numbers in the console's strip: how busy the board is right now.

use anyhow::{Context, Result};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde::Serialize;
use sqlx::SqliteConnection;

/// How recently a member must have made a request to count as active.
const ACTIVE: SignedDuration = SignedDuration::from_mins(5);

/// How far back "recent messages" reaches.
const RECENT: SignedDuration = SignedDuration::from_hours(24);

/// The board at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(super) struct Overview {
    /// Members that made a request in the last 5 minutes.
    pub(super) active_members: i64,
    /// Messages somebody still has pending: sent to them (or mentioning them), not acknowledged.
    pub(super) pending_messages: i64,
    /// Messages sent in the last 24 hours.
    pub(super) messages_last_day: i64,
}

/// The overview as of `now`. Times are compared as instants, never as the text they are stored
/// as.
pub(super) async fn read(conn: &mut SqliteConnection, now: Timestamp) -> Result<Overview> {
    let active_since = now.checked_sub(ACTIVE).unwrap_or(now).to_sqlx();
    let recent_since = now.checked_sub(RECENT).unwrap_or(now).to_sqlx();
    let row = sqlx::query!(
        r#"select
               (select count(*) from "member"
                where "last_seen" is not null
                  and unixepoch("last_seen", 'subsec') >= unixepoch($1, 'subsec'))
                   as "active_members!: i64",
               (select count(distinct "message_seq") from "delivery"
                where "acknowledged_at" is null) as "pending_messages!: i64",
               (select count(*) from "message"
                where unixepoch("sent_at", 'subsec') >= unixepoch($2, 'subsec'))
                   as "messages_last_day!: i64""#,
        active_since,
        recent_since,
    )
    .fetch_one(conn)
    .await
    .context("counting the board's activity")?;
    Ok(Overview {
        active_members: row.active_members,
        pending_messages: row.pending_messages,
        messages_last_day: row.messages_last_day,
    })
}
