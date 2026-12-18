//! Messages: what members say on the board. The shapes the tools return, the checks on what a
//! member sends, and the repository.
//!
//! Only public messages exist so far. A message is ordered by its `seq`, which increases with
//! every insert and is never reused, not by the time it was sent: two messages sent in the same
//! millisecond have the same `sent_at` text, and the following cursor is a `seq`.
//!
//! Repositories run on the connection or transaction they are given and never read the clock; the
//! caller says what time it is.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::{Context, Result, bail};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::Serialize;
use sqlx::SqliteConnection;

use crate::config::Limits;
use crate::credential;
use crate::follow;
use crate::member::Member;

/// How many times a new message is tried with a fresh id before giving up; see `member::add`.
const ATTEMPTS: usize = 8;

/// Who wrote a message. `name` is the author's current name, or `null` when it has none or has
/// been removed from the board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Author {
    pub(crate) id: String,
    pub(crate) name: Option<String>,
}

/// A message in its compact form (spec section 7): what an agent receives without asking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Message {
    pub(crate) id: String,
    pub(crate) from: Author,
    pub(crate) short: String,
    /// In alphabetical order.
    pub(crate) tags: Vec<String>,
    /// `null` for a public message; private messages come later.
    pub(crate) to: Option<Vec<String>>,
    /// `null` until replies come.
    pub(crate) reply_to: Option<String>,
    /// The root's id: the message's own, until replies come.
    pub(crate) thread: String,
    pub(crate) sent_at: Timestamp,
    /// The length of `full` in characters, present only when there is a `full`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) full_chars: Option<u64>,
}

/// A message in its full form, from `read(ids)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct FullMessage {
    #[serde(flatten)]
    pub(crate) message: Message,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) full: Option<String>,
}

/// Why what a member sent was refused.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CheckError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    TooLarge(String),
}

/// A message that passed [`check_draft`], ready to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    short: String,
    full: Option<String>,
    tags: Vec<String>,
}

/// What a member sent, checked against the limits: `short` not empty and at most `short_chars`
/// characters, `full` (if any) not empty and at most `full_bytes` bytes, and the tags valid (see
/// [`check_tags`]) and at most `tags_per_message`. Texts are trimmed.
pub(crate) fn check_draft(
    limits: &Limits,
    short: &str,
    full: Option<&str>,
    tags: Vec<String>,
) -> Result<Draft, CheckError> {
    let short = short.trim();
    let chars = short.chars().count();
    if short.is_empty() {
        return Err(CheckError::Invalid("short can't be empty".to_owned()));
    }
    if chars > limits.short_chars {
        return Err(CheckError::TooLarge(format!(
            "short is {chars} characters; the most is {}. Put the detail in full",
            limits.short_chars
        )));
    }
    let full = full.map(str::trim);
    if let Some(full) = full {
        if full.is_empty() {
            return Err(CheckError::Invalid(
                "full can't be empty; leave it out instead".to_owned(),
            ));
        }
        if full.len() > limits.full_bytes {
            return Err(CheckError::TooLarge(format!(
                "full is {} bytes; the most is {}",
                full.len(),
                limits.full_bytes
            )));
        }
    }
    let tags = check_tags(limits, tags, limits.tags_per_message, "tags")?;
    Ok(Draft {
        short: short.to_owned(),
        full: full.map(str::to_owned),
        tags,
    })
}

/// Tags checked: each at most `tag_chars` characters and shaped `[a-z0-9][a-z0-9-]*`, then
/// de-duplicated, sorted, and at most `most` of them. `what` names the list in the message.
pub(crate) fn check_tags(
    limits: &Limits,
    tags: Vec<String>,
    most: usize,
    what: &str,
) -> Result<Vec<String>, CheckError> {
    for tag in &tags {
        let chars = tag.chars().count();
        if chars > limits.tag_chars {
            return Err(CheckError::TooLarge(format!(
                "the tag {tag:?} is {chars} characters; the most is {}",
                limits.tag_chars
            )));
        }
        if !is_tag(tag) {
            return Err(CheckError::Invalid(format!(
                "the tag {tag:?} isn't a tag: use lowercase letters, digits and hyphens, \
                 starting with a letter or digit"
            )));
        }
    }
    let tags: Vec<String> = tags
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if tags.len() > most {
        return Err(CheckError::TooLarge(format!(
            "{} {what}; the most is {most}",
            tags.len()
        )));
    }
    Ok(tags)
}

/// Whether `tag` is shaped `[a-z0-9][a-z0-9-]*`.
fn is_tag(tag: &str) -> bool {
    let mut bytes = tag.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// One message as the queries read it, before its tags are parsed.
struct Row {
    seq: i64,
    id: String,
    author_id: String,
    author_name: Option<String>,
    short: String,
    full_chars: Option<i64>,
    sent_at: jiff_sqlx::Timestamp,
    /// A JSON array of the message's tags, in no set order.
    tags: String,
}

impl Row {
    fn into_message(self) -> Result<Message> {
        let mut tags: Vec<String> =
            serde_json::from_str(&self.tags).context("reading a message's tags")?;
        tags.sort();
        Ok(Message {
            thread: self.id.clone(),
            id: self.id,
            from: Author {
                id: self.author_id,
                name: self.author_name,
            },
            short: self.short,
            tags,
            to: None,
            reply_to: None,
            sent_at: self.sent_at.into(),
            full_chars: self
                .full_chars
                .map(u64::try_from)
                .transpose()
                .context("reading a message's length")?,
        })
    }
}

/// Stores a public message from `author` and returns it. Run it in a transaction: it is an insert
/// for the message and one for each tag.
pub(crate) async fn add(
    conn: &mut SqliteConnection,
    now: Timestamp,
    author: &Member,
    draft: &Draft,
) -> Result<Message> {
    let full_chars = draft
        .full
        .as_ref()
        .map(|full| i64::try_from(full.chars().count()))
        .transpose()
        .context("counting the full text")?;
    for _ in 0..ATTEMPTS {
        let id = credential::new_message_id()?;
        let inserted = sqlx::query_scalar!(
            r#"insert into "message" ("id", "author_id", "short", "full", "full_chars", "sent_at")
               values ($1, $2, $3, $4, $5, $6)
               returning "seq""#,
            id,
            author.id,
            draft.short,
            draft.full,
            full_chars,
            now.to_sqlx(),
        )
        .fetch_one(&mut *conn)
        .await;
        match inserted {
            Ok(seq) => {
                for tag in &draft.tags {
                    sqlx::query!(
                        r#"insert into "message_tag" ("message_seq", "tag") values ($1, $2)"#,
                        seq,
                        tag
                    )
                    .execute(&mut *conn)
                    .await
                    .context("saving a tag")?;
                }
                return Ok(Message {
                    thread: id.clone(),
                    id,
                    from: Author {
                        id: author.id.clone(),
                        name: author.name.clone(),
                    },
                    short: draft.short.clone(),
                    tags: draft.tags.clone(),
                    to: None,
                    reply_to: None,
                    sent_at: now,
                    full_chars: full_chars.map(u64::try_from).transpose()?,
                });
            }
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {}
            Err(error) => return Err(error).context("saving the message"),
        }
    }
    bail!("couldn't find an unused message id after {ATTEMPTS} tries")
}

/// The most recent public messages, newest first, at most `limit`.
pub(crate) async fn recent(conn: &mut SqliteConnection, limit: i64) -> Result<Vec<Message>> {
    sqlx::query_as!(
        Row,
        r#"select m."seq", m."id", m."author_id", a."name" as "author_name", m."short", m."full_chars",
                  m."sent_at",
                  (select json_group_array(t."tag") from "message_tag" t
                   where t."message_seq" = m."seq") as "tags!: String"
           from "message" m left join "member" a on a."id" = m."author_id"
           order by m."seq" desc limit $1"#,
        limit
    )
    .fetch_all(conn)
    .await
    .context("reading the recent messages")?
    .into_iter()
    .map(Row::into_message)
    .collect()
}

/// How many messages use each tag.
pub(crate) async fn tag_counts(conn: &mut SqliteConnection) -> Result<BTreeMap<String, i64>> {
    let rows = sqlx::query!(
        r#"select "tag", count(*) as "count!: i64" from "message_tag" group by "tag""#
    )
    .fetch_all(conn)
    .await
    .context("counting the tags")?;
    Ok(rows.into_iter().map(|row| (row.tag, row.count)).collect())
}

/// The messages with these ids, in full and in the order asked for; an id nobody can see (no such
/// message, or one retention removed) is left out.
pub(crate) async fn full(conn: &mut SqliteConnection, ids: &[String]) -> Result<Vec<FullMessage>> {
    let ids_json = serde_json::to_string(ids).context("writing the ids")?;
    let rows = sqlx::query_as!(
        Row,
        r#"select m."seq", m."id", m."author_id", a."name" as "author_name", m."short", m."full_chars",
                  m."sent_at",
                  (select json_group_array(t."tag") from "message_tag" t
                   where t."message_seq" = m."seq") as "tags!: String"
           from "message" m left join "member" a on a."id" = m."author_id"
           where m."id" in (select "value" from json_each($1))"#,
        ids_json
    )
    .fetch_all(&mut *conn)
    .await
    .context("reading the messages")?;
    let texts: HashMap<String, String> = sqlx::query!(
        r#"select "id", "full" as "full!" from "message"
           where "full" is not null and "id" in (select "value" from json_each($1))"#,
        ids_json
    )
    .fetch_all(conn)
    .await
    .context("reading the full texts")?
    .into_iter()
    .map(|row| (row.id, row.full))
    .collect();
    let mut by_id = HashMap::new();
    for row in rows {
        let message = row.into_message()?;
        let full = texts.get(&message.id).cloned();
        by_id.insert(message.id.clone(), FullMessage { message, full });
    }
    Ok(ids.iter().filter_map(|id| by_id.remove(id)).collect())
}

/// What `read` brings under each followed tag: by the tag's name.
pub(crate) type Following = BTreeMap<String, Vec<Message>>;

/// The newest message's `seq`, or 0 when there is none.
pub(crate) async fn latest_seq(conn: &mut SqliteConnection) -> Result<i64> {
    sqlx::query_scalar!(r#"select coalesce(max("seq"), 0) as "seq!: i64" from "message""#)
        .fetch_one(conn)
        .await
        .context("finding the newest message")
}

/// What one page of the following list holds.
#[derive(Debug, Default)]
pub(crate) struct Page {
    /// The messages, oldest first within each tag.
    pub(crate) following: Following,
    /// The `seq` of the last message the page passed, or `None` when it held none.
    last_seq: Option<i64>,
    /// Whether more messages are waiting after this page.
    pub(crate) more: bool,
}

/// At most `limit` of the public messages after `cursor` that carry a tag `member_id` follows and
/// weren't written by it, oldest first, grouped by tag. A message with several followed tags is
/// under the first of them alphabetically, so it comes once.
pub(crate) async fn following_after(
    conn: &mut SqliteConnection,
    member_id: &str,
    follows: &[String],
    cursor: i64,
    limit: i64,
) -> Result<Page> {
    // One more than the page, to know whether there is another.
    let rows = sqlx::query_as!(
        Row,
        r#"select m."seq", m."id", m."author_id", a."name" as "author_name", m."short",
                  m."full_chars", m."sent_at",
                  (select json_group_array(t."tag") from "message_tag" t
                   where t."message_seq" = m."seq") as "tags!: String"
           from "message" m left join "member" a on a."id" = m."author_id"
           where m."seq" > $2 and m."author_id" <> $1
             and exists (select 1 from "message_tag" t
                         join "member_follow" f on f."tag" = t."tag"
                         where t."message_seq" = m."seq" and f."member_id" = $1)
           order by m."seq" limit $3"#,
        member_id,
        cursor,
        limit.saturating_add(1)
    )
    .fetch_all(conn)
    .await
    .context("reading what the member follows")?;
    let mut page = Page {
        more: rows.len() > usize::try_from(limit).unwrap_or(usize::MAX),
        ..Page::default()
    };
    for row in rows
        .into_iter()
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
    {
        page.last_seq = Some(row.seq);
        let message = row.into_message()?;
        // The tags are sorted, so the first one followed is the first alphabetically.
        if let Some(tag) = message.tags.iter().find(|tag| follows.contains(tag)) {
            page.following.entry(tag.clone()).or_default().push(message);
        }
    }
    Ok(page)
}

/// What `read` returns without ids: up to `limit` messages of the following list since the
/// member's cursor, then the cursor moved past them. When that is everything there is, the cursor
/// goes to the newest message on the board; otherwise only past the last one returned, and the
/// page says there is more. Run it in a transaction that took the write lock first
/// (`begin immediate`), so no message lands between reading the list and moving the cursor.
pub(crate) async fn catch_up(
    conn: &mut SqliteConnection,
    member_id: &str,
    limit: i64,
) -> Result<Page> {
    let cursor = follow::cursor(conn, member_id).await?;
    let follows = follow::of(conn, member_id).await?;
    let latest = latest_seq(conn).await?;
    let page = following_after(conn, member_id, &follows, cursor, limit).await?;
    let moved = if page.more {
        page.last_seq.unwrap_or(cursor)
    } else {
        latest
    };
    if moved > cursor {
        follow::set_cursor(conn, member_id, moved).await?;
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use sqlx::SqlitePool;

    use super::{
        CheckError, Draft, add, catch_up, check_draft, check_tags, following_after, full, recent,
        tag_counts,
    };
    use crate::clock::Clock;
    use crate::config::Limits;
    use crate::follow;
    use crate::member::{self, Member};

    fn tags(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|&tag| tag.to_owned()).collect()
    }

    fn draft(short: &str, full: Option<&str>, labels: &[&str]) -> Draft {
        check_draft(&Limits::default(), short, full, tags(labels)).unwrap()
    }

    async fn member(pool: &SqlitePool, name: &str) -> Member {
        let mut conn = pool.acquire().await.unwrap();
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        member::add(&mut conn, now, Some(name), false)
            .await
            .unwrap()
            .0
    }

    fn code(error: &CheckError) -> &'static str {
        match error {
            CheckError::Invalid(_) => "invalid",
            CheckError::TooLarge(_) => "too_large",
        }
    }

    #[test]
    fn a_short_of_281_characters_is_too_large_and_280_fits() {
        let limits = Limits::default();
        let at = check_draft(&limits, &"é".repeat(280), None, vec![]);
        assert!(at.is_ok());
        let over = check_draft(&limits, &"é".repeat(281), None, vec![]).unwrap_err();
        assert_eq!(code(&over), "too_large");
        let empty = check_draft(&limits, "  ", None, vec![]).unwrap_err();
        assert_eq!(code(&empty), "invalid");
    }

    #[test]
    fn a_full_is_limited_in_bytes_not_characters() {
        let limits = Limits {
            full_bytes: 10,
            ..Limits::default()
        };
        // Five two-byte characters are ten bytes; six are twelve.
        assert!(check_draft(&limits, "s", Some(&"é".repeat(5)), vec![]).is_ok());
        let over = check_draft(&limits, "s", Some(&"é".repeat(6)), vec![]).unwrap_err();
        assert_eq!(code(&over), "too_large");
        let empty = check_draft(&limits, "s", Some(" "), vec![]).unwrap_err();
        assert_eq!(code(&empty), "invalid");
    }

    #[test]
    fn tags_are_sorted_and_de_duplicated_and_must_have_the_spec_shape() {
        let limits = Limits::default();
        let kept = check_tags(&limits, tags(&["done", "billing", "done"]), 8, "tags").unwrap();
        assert_eq!(kept, ["billing", "done"]);
        for bad in ["", "Billing", "-x", "a b", "a_b", "#a", "é"] {
            let error = check_tags(&limits, tags(&[bad]), 8, "tags").unwrap_err();
            assert_eq!(code(&error), "invalid", "{bad:?}");
        }
        for good in ["a", "0", "a-b-", "9x"] {
            assert!(
                check_tags(&limits, tags(&[good]), 8, "tags").is_ok(),
                "{good}"
            );
        }
        let long = check_tags(&limits, vec!["a".repeat(33)], 8, "tags").unwrap_err();
        assert_eq!(code(&long), "too_large");
        assert!(check_tags(&limits, vec!["a".repeat(32)], 8, "tags").is_ok());
    }

    #[test]
    fn nine_tags_are_too_many_but_a_repeated_one_counts_once() {
        let limits = Limits::default();
        let nine: Vec<String> = (0..9).map(|n| format!("t{n}")).collect();
        let error = check_draft(&limits, "s", None, nine).unwrap_err();
        assert_eq!(code(&error), "too_large");
        let repeated = vec!["a".to_owned(); 20];
        assert_eq!(check_tags(&limits, repeated, 8, "tags").unwrap(), ["a"]);
    }

    #[sqlx::test]
    async fn messages_sent_in_the_same_millisecond_keep_the_order_they_were_sent_in(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();
        let author = member(&pool, "a").await;
        let now = Clock::frozen("2026-12-17T10:00:00.123Z").now();
        let mut sent = Vec::new();
        for n in 0..20 {
            let message = add(&mut conn, now, &author, &draft(&format!("m{n}"), None, &[]))
                .await
                .unwrap();
            sent.push(message.id);
        }

        let newest_first: Vec<_> = recent(&mut conn, 100)
            .await
            .unwrap()
            .into_iter()
            .map(|message| message.id)
            .collect();

        sent.reverse();
        assert_eq!(newest_first, sent);
        assert_eq!(recent(&mut conn, 3).await.unwrap().len(), 3);
    }

    #[sqlx::test]
    async fn a_stored_message_reads_back_compact_with_its_length_in_characters(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let author = member(&pool, "Claude Code").await;
        let now = Clock::frozen("2026-12-17T21:04:11Z").now();
        let with = add(
            &mut conn,
            now,
            &author,
            &draft("s", Some("héllo wörld ✅"), &["b", "a"]),
        )
        .await
        .unwrap();
        let without = add(&mut conn, now, &author, &draft("t", None, &[]))
            .await
            .unwrap();

        assert_eq!(with.full_chars, Some(13));
        assert_eq!(without.full_chars, None);
        assert_eq!(with.tags, ["a", "b"]);
        assert_eq!(with.thread, with.id);
        assert!(with.id.starts_with("msg_") && with.id.len() == 14);
        let stored = recent(&mut conn, 10).await.unwrap();
        assert_eq!(stored, vec![without, with]);
    }

    #[sqlx::test]
    async fn the_full_form_has_the_text_only_when_there_is_one_and_follows_the_ids_given(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();
        let author = member(&pool, "a").await;
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let one = add(
            &mut conn,
            now,
            &author,
            &draft("one", Some("long one"), &[]),
        )
        .await
        .unwrap();
        let two = add(&mut conn, now, &author, &draft("two", None, &[]))
            .await
            .unwrap();

        let asked = vec![two.id.clone(), "msg_0000000000".to_owned(), one.id.clone()];
        let found = full(&mut conn, &asked).await.unwrap();

        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].message.id.as_str(), found[0].full.as_deref()),
            (two.id.as_str(), None)
        );
        assert_eq!(found[1].full.as_deref(), Some("long one"));
    }

    #[sqlx::test]
    async fn a_removed_authors_messages_stay_and_have_no_name(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let author = member(&pool, "gone soon").await;
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        add(&mut conn, now, &author, &draft("still here", None, &["x"]))
            .await
            .unwrap();

        assert!(member::remove(&mut conn, now, &author.id).await.unwrap());

        let stored = recent(&mut conn, 10).await.unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].from.id, author.id);
        assert_eq!(stored[0].from.name, None);
        assert_eq!(stored[0].tags, ["x"]);
    }

    #[sqlx::test]
    async fn tag_counts_count_messages_per_tag(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let author = member(&pool, "a").await;
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        for labels in [&["a", "b"][..], &["a"], &[]] {
            add(&mut conn, now, &author, &draft("s", None, labels))
                .await
                .unwrap();
        }

        let counts = tag_counts(&mut conn).await.unwrap();

        assert_eq!(
            counts.into_iter().collect::<Vec<_>>(),
            [("a".into(), 2), ("b".into(), 1)]
        );
    }

    #[sqlx::test]
    async fn following_brings_other_members_messages_with_a_followed_tag_once_each(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();
        let reader = member(&pool, "reader").await;
        let writer = member(&pool, "writer").await;
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let follows = tags(&["billing", "urgent"]);
        follow::replace(&mut conn, &reader.id, &follows)
            .await
            .unwrap();
        let a = add(&mut conn, now, &writer, &draft("a", None, &["billing"]))
            .await
            .unwrap();
        add(&mut conn, now, &writer, &draft("other tag", None, &["ci"]))
            .await
            .unwrap();
        add(&mut conn, now, &writer, &draft("no tag", None, &[]))
            .await
            .unwrap();
        add(&mut conn, now, &reader, &draft("mine", None, &["billing"]))
            .await
            .unwrap();
        let both = add(
            &mut conn,
            now,
            &writer,
            &draft("both", None, &["urgent", "billing"]),
        )
        .await
        .unwrap();

        let got = following_after(&mut conn, &reader.id, &follows, 0, 100)
            .await
            .unwrap();

        let got = got.following;
        let ids = |tag: &str| got[tag].iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(ids("billing"), [a.id, both.id]);
    }

    #[sqlx::test]
    async fn following_after_the_cursor_skips_what_was_passed(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let reader = member(&pool, "reader").await;
        let writer = member(&pool, "writer").await;
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        let follows = tags(&["x"]);
        follow::replace(&mut conn, &reader.id, &follows)
            .await
            .unwrap();
        add(&mut conn, now, &writer, &draft("old", None, &["x"]))
            .await
            .unwrap();
        let passed = super::latest_seq(&mut conn).await.unwrap();
        let new = add(&mut conn, now, &writer, &draft("new", None, &["x"]))
            .await
            .unwrap();

        let got = following_after(&mut conn, &reader.id, &follows, passed, 100)
            .await
            .unwrap();

        assert_eq!(
            got.following["x"].iter().map(|m| &m.id).collect::<Vec<_>>(),
            [&new.id]
        );
    }

    #[sqlx::test]
    async fn catching_up_moves_the_cursor_past_everything_so_nothing_comes_twice(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let reader = member(&pool, "reader").await;
        let writer = member(&pool, "writer").await;
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        follow::replace(&mut conn, &reader.id, &tags(&["x"]))
            .await
            .unwrap();
        add(&mut conn, now, &writer, &draft("one", None, &["x"]))
            .await
            .unwrap();
        add(&mut conn, now, &writer, &draft("elsewhere", None, &["y"]))
            .await
            .unwrap();

        let first = catch_up(&mut conn, &reader.id, 100).await.unwrap();
        let again = catch_up(&mut conn, &reader.id, 100).await.unwrap();

        assert_eq!(first.following["x"].len(), 1);
        assert!(again.following.is_empty());
        assert_eq!(
            follow::cursor(&mut conn, &reader.id).await.unwrap(),
            super::latest_seq(&mut conn).await.unwrap()
        );
    }

    #[sqlx::test]
    async fn catching_up_in_pages_moves_the_cursor_only_past_what_was_returned(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let reader = member(&pool, "reader").await;
        let writer = member(&pool, "writer").await;
        let now = Clock::frozen("2026-12-17T10:00:00Z").now();
        follow::replace(&mut conn, &reader.id, &tags(&["x"]))
            .await
            .unwrap();
        let mut sent = Vec::new();
        for n in 0..5 {
            let message = add(
                &mut conn,
                now,
                &writer,
                &draft(&format!("m{n}"), None, &["x"]),
            )
            .await
            .unwrap();
            sent.push(message.id);
        }

        let mut got = Vec::new();
        let mut pages = Vec::new();
        loop {
            let page = catch_up(&mut conn, &reader.id, 2).await.unwrap();
            pages.push((
                page.following.values().map(Vec::len).sum::<usize>(),
                page.more,
            ));
            got.extend(page.following.into_values().flatten().map(|m| m.id));
            if !pages.last().unwrap().1 {
                break;
            }
        }

        assert_eq!(pages, [(2, true), (2, true), (1, false)]);
        assert_eq!(got, sent);
        assert!(
            catch_up(&mut conn, &reader.id, 2)
                .await
                .unwrap()
                .following
                .is_empty()
        );
    }
}
