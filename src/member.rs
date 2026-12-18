//! Members: who may use the board. The domain type and its repository.
//!
//! Repositories run on the connection or transaction they are given and never read the clock; the
//! caller says what time it is.

use anyhow::{Context, Result, bail};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::Serialize;
use sqlx::SqliteConnection;

use crate::credential::{self, Token};

/// The longest a member's name may be, in characters.
pub(crate) const NAME_CHARS: usize = 64;

/// How many times a new member is tried with fresh random values before giving up. A collision
/// of six characters is rare; this many in a row means the generator is broken.
const ATTEMPTS: usize = 8;

/// A member, as `member list` shows it. The token and its hash are not part of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Member {
    pub(crate) id: String,
    pub(crate) name: Option<String>,
    pub(crate) authority: bool,
    pub(crate) created_at: Timestamp,
    pub(crate) last_seen: Option<Timestamp>,
}

/// A name the operator typed, checked: not empty, at most [`NAME_CHARS`] characters.
pub(crate) fn check_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        bail!("the name can't be empty");
    }
    let chars = name.chars().count();
    if chars > NAME_CHARS {
        bail!("the name is {chars} characters; the most is {NAME_CHARS}");
    }
    Ok(name)
}

/// Adds a member with a fresh id and token, and returns both. The token is not recoverable
/// afterwards: only its hash is stored.
pub(crate) async fn add(
    conn: &mut SqliteConnection,
    now: Timestamp,
    name: Option<&str>,
    authority: bool,
) -> Result<(Member, Token)> {
    let name = name.map(check_name).transpose()?;
    for _ in 0..ATTEMPTS {
        let id = credential::new_id()?;
        let token = Token::generate()?;
        let hash = token.hash();
        let inserted = sqlx::query!(
            r#"insert into "member" ("id", "name", "token_hash", "authority", "created_at")
               values ($1, $2, $3, $4, $5)"#,
            id,
            name,
            &hash[..],
            authority,
            now.to_sqlx(),
        )
        .execute(&mut *conn)
        .await;
        match inserted {
            Ok(_) => {
                let member = Member {
                    id,
                    name: name.map(str::to_owned),
                    authority,
                    created_at: now,
                    last_seen: None,
                };
                return Ok((member, token));
            }
            // The id, or (never in practice) the token hash, was taken: draw again.
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {}
            Err(error) => return Err(error).context("adding the member"),
        }
    }
    bail!("couldn't find an unused id after {ATTEMPTS} tries")
}

/// Every member, oldest first.
pub(crate) async fn list(conn: &mut SqliteConnection) -> Result<Vec<Member>> {
    let rows = sqlx::query!(
        r#"select "id", "name", "authority", "created_at", "last_seen"
           from "member" order by "created_at", "id""#
    )
    .fetch_all(conn)
    .await
    .context("listing the members")?;
    Ok(rows
        .into_iter()
        .map(|row| Member {
            id: row.id,
            name: row.name,
            authority: row.authority,
            created_at: row.created_at.into(),
            last_seen: row.last_seen.map(Into::into),
        })
        .collect())
}

/// Removes a member; whether there was one.
pub(crate) async fn remove(conn: &mut SqliteConnection, id: &str) -> Result<bool> {
    let done = sqlx::query!(r#"delete from "member" where "id" = $1"#, id)
        .execute(conn)
        .await
        .context("removing the member")?;
    Ok(done.rows_affected() > 0)
}

/// Replaces a member's token with a new one, which stops the old one working. `None` when there
/// is no such member.
pub(crate) async fn rotate_token(conn: &mut SqliteConnection, id: &str) -> Result<Option<Token>> {
    for _ in 0..ATTEMPTS {
        let token = Token::generate()?;
        let hash = token.hash();
        let updated = sqlx::query!(
            r#"update "member" set "token_hash" = $2 where "id" = $1"#,
            id,
            &hash[..],
        )
        .execute(&mut *conn)
        .await;
        match updated {
            Ok(done) => return Ok((done.rows_affected() > 0).then_some(token)),
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {}
            Err(error) => return Err(error).context("issuing the token"),
        }
    }
    bail!("couldn't find an unused token after {ATTEMPTS} tries")
}

/// Turns a member's authority on or off; whether there was such a member.
pub(crate) async fn set_authority(
    conn: &mut SqliteConnection,
    id: &str,
    authority: bool,
) -> Result<bool> {
    let done = sqlx::query!(
        r#"update "member" set "authority" = $2 where "id" = $1"#,
        id,
        authority,
    )
    .execute(conn)
    .await
    .context("changing the authority")?;
    Ok(done.rows_affected() > 0)
}

/// The id of the member a presented token belongs to, by hashing it and looking the hash up.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the MCP endpoint authenticates with it")
)]
pub(crate) async fn id_for_token(
    conn: &mut SqliteConnection,
    token: &Token,
) -> Result<Option<String>> {
    let hash = token.hash();
    sqlx::query_scalar!(
        r#"select "id" from "member" where "token_hash" = $1"#,
        &hash[..]
    )
    .fetch_optional(conn)
    .await
    .context("looking the token up")
}

#[cfg(test)]
mod tests {
    use sqlx::SqlitePool;

    use super::{
        Member, NAME_CHARS, add, check_name, id_for_token, list, remove, rotate_token,
        set_authority,
    };
    use crate::clock::Clock;
    use crate::credential::Token;

    #[test]
    fn a_name_of_65_characters_is_refused_and_64_is_kept() {
        assert!(check_name(&"é".repeat(NAME_CHARS)).is_ok());
        assert!(check_name(&"é".repeat(NAME_CHARS + 1)).is_err());
        assert!(check_name("  ").is_err());
        assert_eq!(check_name("  CI ").unwrap(), "CI");
    }

    #[sqlx::test]
    async fn the_token_shown_at_creation_finds_the_member_and_nothing_else_does(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let (member, token) = add(&mut conn, now, Some("CI"), false).await.unwrap();
        let other = Token::generate().unwrap();

        assert_eq!(
            id_for_token(&mut conn, &token).await.unwrap(),
            Some(member.id)
        );
        assert_eq!(id_for_token(&mut conn, &other).await.unwrap(), None);
    }

    #[sqlx::test]
    async fn a_new_token_revokes_the_old_one(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let (member, old) = add(&mut conn, now, None, false).await.unwrap();

        let new = rotate_token(&mut conn, &member.id).await.unwrap().unwrap();

        assert_eq!(id_for_token(&mut conn, &old).await.unwrap(), None);
        assert_eq!(
            id_for_token(&mut conn, &new).await.unwrap(),
            Some(member.id)
        );
    }

    #[sqlx::test]
    async fn a_removed_members_token_stops_working(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let (member, token) = add(&mut conn, now, None, false).await.unwrap();

        assert!(remove(&mut conn, &member.id).await.unwrap());

        assert_eq!(id_for_token(&mut conn, &token).await.unwrap(), None);
        assert!(!remove(&mut conn, &member.id).await.unwrap());
    }

    #[sqlx::test]
    async fn a_token_or_authority_change_for_an_unknown_id_changes_nothing(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        assert!(rotate_token(&mut conn, "m_000000").await.unwrap().is_none());
        assert!(!set_authority(&mut conn, "m_000000", true).await.unwrap());
    }

    #[sqlx::test]
    async fn the_list_has_the_stored_times_and_authority_and_no_secret(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let now = Clock::frozen("2026-12-17T10:00:00.123Z").now();
        let (member, _) = add(&mut conn, now, Some("Claude Code, billing"), true)
            .await
            .unwrap();
        assert!(set_authority(&mut conn, &member.id, false).await.unwrap());

        let members = list(&mut conn).await.unwrap();

        let expected = Member {
            authority: false,
            ..member
        };
        assert_eq!(members, vec![expected]);
        assert_eq!(members[0].created_at, now);
    }
}
