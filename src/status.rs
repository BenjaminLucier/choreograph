//! Status: the short lines a member keeps on the board about what it is doing. The repository.
//!
//! A member's status is replaced whole, never edited line by line.

use std::collections::HashMap;

use anyhow::{Context, Result};
use sqlx::SqliteConnection;

/// Replaces `member_id`'s status with `entries`, in that order. An empty list clears it. Run it in
/// a transaction: it is a delete and then inserts.
pub(crate) async fn replace(
    conn: &mut SqliteConnection,
    member_id: &str,
    entries: &[String],
) -> Result<()> {
    sqlx::query!(
        r#"delete from "status_entry" where "member_id" = $1"#,
        member_id
    )
    .execute(&mut *conn)
    .await
    .context("clearing the status")?;
    for (position, text) in (0_i64..).zip(entries) {
        sqlx::query!(
            r#"insert into "status_entry" ("member_id", "position", "text") values ($1, $2, $3)"#,
            member_id,
            position,
            text,
        )
        .execute(&mut *conn)
        .await
        .context("saving the status")?;
    }
    Ok(())
}

/// One member's status, in the order it was given.
pub(crate) async fn of(conn: &mut SqliteConnection, member_id: &str) -> Result<Vec<String>> {
    sqlx::query_scalar!(
        r#"select "text" from "status_entry" where "member_id" = $1 order by "position""#,
        member_id
    )
    .fetch_all(conn)
    .await
    .context("reading the status")
}

/// Every member's status, by member id; a member with none has no key.
pub(crate) async fn all(conn: &mut SqliteConnection) -> Result<HashMap<String, Vec<String>>> {
    let rows = sqlx::query!(
        r#"select "member_id", "text" from "status_entry" order by "member_id", "position""#
    )
    .fetch_all(conn)
    .await
    .context("reading the status")?;
    let mut by_member: HashMap<String, Vec<String>> = HashMap::new();
    for row in rows {
        by_member.entry(row.member_id).or_default().push(row.text);
    }
    Ok(by_member)
}

#[cfg(test)]
mod tests {
    use sqlx::SqlitePool;

    use super::{all, of, replace};
    use crate::clock::Clock;
    use crate::member::{add, remove};

    fn lines(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|&entry| entry.to_owned()).collect()
    }

    #[sqlx::test]
    async fn replacing_a_status_keeps_the_order_given_and_drops_the_old_lines(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let (member, _) = add(&mut conn, now, None, false).await.unwrap();

        replace(&mut conn, &member.id, &lines(&["b", "a", "c"]))
            .await
            .unwrap();
        assert_eq!(
            all(&mut conn).await.unwrap()[&member.id],
            lines(&["b", "a", "c"])
        );

        replace(&mut conn, &member.id, &lines(&["z"]))
            .await
            .unwrap();
        assert_eq!(all(&mut conn).await.unwrap()[&member.id], lines(&["z"]));
        assert_eq!(of(&mut conn, &member.id).await.unwrap(), lines(&["z"]));
    }

    #[sqlx::test]
    async fn an_empty_list_clears_the_status_and_leaves_other_members_alone(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let (one, _) = add(&mut conn, now, None, false).await.unwrap();
        let (two, _) = add(&mut conn, now, None, false).await.unwrap();
        replace(&mut conn, &one.id, &lines(&["x"])).await.unwrap();
        replace(&mut conn, &two.id, &lines(&["y"])).await.unwrap();

        replace(&mut conn, &one.id, &[]).await.unwrap();

        let status = all(&mut conn).await.unwrap();
        assert!(!status.contains_key(&one.id));
        assert_eq!(status[&two.id], lines(&["y"]));
    }

    #[sqlx::test]
    async fn removing_a_member_removes_its_status(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let (member, _) = add(&mut conn, now, None, false).await.unwrap();
        replace(&mut conn, &member.id, &lines(&["x"]))
            .await
            .unwrap();

        assert!(remove(&mut conn, now, &member.id).await.unwrap());

        assert!(all(&mut conn).await.unwrap().is_empty());
    }
}
