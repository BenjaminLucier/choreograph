//! Follows: the tags a member receives public messages for, and how far it has read them.
//! The repository.

#![expect(
    dead_code,
    reason = "the tools that use these come in the next commits; this goes with the last"
)]

use anyhow::{Context, Result};
use sqlx::SqliteConnection;

/// Replaces `member_id`'s followed tags with `tags`, already checked. An empty list follows
/// nothing. Run it in a transaction: it is a delete and then inserts.
pub(crate) async fn replace(
    conn: &mut SqliteConnection,
    member_id: &str,
    tags: &[String],
) -> Result<()> {
    sqlx::query!(
        r#"delete from "member_follow" where "member_id" = $1"#,
        member_id
    )
    .execute(&mut *conn)
    .await
    .context("clearing the followed tags")?;
    for tag in tags {
        sqlx::query!(
            r#"insert into "member_follow" ("member_id", "tag") values ($1, $2)"#,
            member_id,
            tag
        )
        .execute(&mut *conn)
        .await
        .context("saving a followed tag")?;
    }
    Ok(())
}

/// The tags a member follows, in alphabetical order.
pub(crate) async fn of(conn: &mut SqliteConnection, member_id: &str) -> Result<Vec<String>> {
    sqlx::query_scalar!(
        r#"select "tag" from "member_follow" where "member_id" = $1 order by "tag""#,
        member_id
    )
    .fetch_all(conn)
    .await
    .context("reading the followed tags")
}

/// The `seq` of the last message the member's `read` has passed; 0 before its first read.
pub(crate) async fn cursor(conn: &mut SqliteConnection, member_id: &str) -> Result<i64> {
    sqlx::query_scalar!(
        r#"select "following_cursor" from "member" where "id" = $1"#,
        member_id
    )
    .fetch_optional(conn)
    .await
    .context("reading the cursor")
    .map(Option::unwrap_or_default)
}

/// Moves the member's cursor to `seq`.
pub(crate) async fn set_cursor(
    conn: &mut SqliteConnection,
    member_id: &str,
    seq: i64,
) -> Result<()> {
    sqlx::query!(
        r#"update "member" set "following_cursor" = $2 where "id" = $1"#,
        member_id,
        seq
    )
    .execute(conn)
    .await
    .context("moving the cursor")?;
    Ok(())
}
