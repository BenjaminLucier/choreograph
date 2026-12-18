//! Private groups: the fixed set of members who can see a private message and its replies (spec
//! section 4). The repository.
//!
//! A group is its member set: the same set is always the same group, whoever sends to it, and a
//! different set is a different group. Nobody is ever added to or removed from one.

use anyhow::{Context, Result};
use sqlx::SqliteConnection;

/// The group whose members are exactly `members` (public ids, already without repeats), made when
/// there is none yet. Run it in a transaction that holds the write lock: it reads, then inserts.
pub(crate) async fn find_or_create(conn: &mut SqliteConnection, members: &[String]) -> Result<i64> {
    let mut sorted = members.to_vec();
    sorted.sort();
    let key = sorted.join(",");
    let found = sqlx::query_scalar!(
        r#"select "id" from "private_group" where "members" = $1"#,
        key
    )
    .fetch_optional(&mut *conn)
    .await
    .context("looking for the group")?;
    if let Some(id) = found {
        return Ok(id);
    }
    let id = sqlx::query_scalar!(
        r#"insert into "private_group" ("members") values ($1) returning "id""#,
        key
    )
    .fetch_one(&mut *conn)
    .await
    .context("making the group")?;
    for member in &sorted {
        sqlx::query!(
            r#"insert into "private_group_member" ("group_id", "member_id") values ($1, $2)"#,
            id,
            member
        )
        .execute(&mut *conn)
        .await
        .context("saving a group member")?;
    }
    Ok(id)
}

/// The group's members, sorted: removed members' ids included.
pub(crate) async fn members(conn: &mut SqliteConnection, group_id: i64) -> Result<Vec<String>> {
    sqlx::query_scalar!(
        r#"select "member_id" from "private_group_member" where "group_id" = $1
           order by "member_id""#,
        group_id
    )
    .fetch_all(conn)
    .await
    .context("reading the group")
}

#[cfg(test)]
mod tests {
    use sqlx::SqlitePool;

    use super::{find_or_create, members};

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    #[sqlx::test]
    async fn the_same_members_in_any_order_are_one_group_and_another_set_is_another(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();

        let one = find_or_create(&mut conn, &ids(&["m_bbbbbb", "m_aaaaaa"]))
            .await
            .unwrap();
        let again = find_or_create(&mut conn, &ids(&["m_aaaaaa", "m_bbbbbb"]))
            .await
            .unwrap();
        let wider = find_or_create(&mut conn, &ids(&["m_aaaaaa", "m_bbbbbb", "m_cccccc"]))
            .await
            .unwrap();

        assert_eq!(one, again);
        assert_ne!(one, wider);
        assert_eq!(
            members(&mut conn, one).await.unwrap(),
            ["m_aaaaaa", "m_bbbbbb"]
        );
        assert_eq!(members(&mut conn, wider).await.unwrap().len(), 3);
    }
}
