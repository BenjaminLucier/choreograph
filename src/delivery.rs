//! Delivery: the messages that are for a member, and what it did with them (spec section 5). The
//! repository.
//!
//! A `delivery` row is made when a message is sent, for each member it is for. It is pending until
//! the member acknowledges it, or replies to it. It is *seen* when it was first returned by the
//! member's `read`.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::SqliteConnection;

use crate::message::CheckError;

/// Why an acknowledgement was refused.
#[derive(Debug, thiserror::Error)]
pub(crate) enum AckError {
    /// A message that doesn't exist or the member can't see.
    #[error("{0} does not exist or is not visible to you")]
    NotVisible(String),
    /// A message the member can see that isn't for it.
    #[error("{0} is not for you, so there is nothing to acknowledge")]
    NotForYou(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

/// An emoji checked: one emoji and nothing else, such as 👀 ✅ 🙅, a flag, a skin-toned or a
/// family emoji (which is several characters but one grapheme), kept in its fully qualified form,
/// so `🐿` and `🐿️` are the same. Surrounding whitespace is dropped. Any other text is refused:
/// words are a reply.
///
/// What counts is Unicode's list of emoji (the `emojis` crate), so a single letter, a digit
/// without its keycap, two emoji together and an emoji with text are all refused.
pub(crate) fn check_emoji(emoji: &str) -> Result<&'static str, CheckError> {
    emojis::get(emoji.trim())
        .map(emojis::Emoji::as_str)
        .ok_or_else(|| {
            CheckError::Invalid(
                "emoji must be one emoji, such as 👀 ✅ 🙅; to say anything in words, reply instead"
                    .to_owned(),
            )
        })
}

/// Makes the message `message_seq` pending for each of `members`, who must be members: an id that
/// belongs to nobody is skipped. Run it in the transaction that stores the message.
pub(crate) async fn create(
    conn: &mut SqliteConnection,
    message_seq: i64,
    members: &BTreeSet<String>,
) -> Result<()> {
    let members_json = serde_json::to_string(members).context("writing the members")?;
    sqlx::query!(
        r#"insert into "delivery" ("message_seq", "member_id")
           select $1, mem."id" from "member" mem
           where mem."id" in (select "value" from json_each($2))"#,
        message_seq,
        members_json
    )
    .execute(conn)
    .await
    .context("saving who the message is for")?;
    Ok(())
}

/// A reply acknowledges the message it answers for the replier, when that is pending for it, with
/// no emoji.
pub(crate) async fn acknowledge_reply(
    conn: &mut SqliteConnection,
    now: Timestamp,
    member_id: &str,
    answered_id: &str,
) -> Result<()> {
    sqlx::query!(
        r#"update "delivery"
           set "acknowledged_at" = $3, "seen_at" = coalesce("seen_at", $3)
           where "member_id" = $1 and "acknowledged_at" is null
             and "message_seq" = (select "seq" from "message" where "id" = $2)"#,
        member_id,
        answered_id,
        now.to_sqlx(),
    )
    .execute(conn)
    .await
    .context("acknowledging the message answered")?;
    Ok(())
}

/// Acknowledges messages for `member_id`, with `emoji` (already checked) or none. Acknowledging
/// again replaces the emoji. Nothing changes unless every id is a message the member can see and
/// that is for it: run it in a transaction, and the first refusal is the error.
pub(crate) async fn acknowledge(
    conn: &mut SqliteConnection,
    now: Timestamp,
    member_id: &str,
    ids: &[String],
    emoji: Option<&str>,
) -> Result<(), AckError> {
    let ids_json = serde_json::to_string(ids).context("writing the ids")?;
    let known = sqlx::query!(
        r#"select m."id", d."member_id" is not null as "for_you!: bool"
           from "message" m
           join "message_visible" v on v."message_seq" = m."seq" and v."member_id" = $1
           left join "delivery" d on d."message_seq" = m."seq" and d."member_id" = $1
           where m."id" in (select "value" from json_each($2))"#,
        member_id,
        ids_json
    )
    .fetch_all(&mut *conn)
    .await
    .context("looking for the messages")?;
    for id in ids {
        match known.iter().find(|row| &row.id == id) {
            None => return Err(AckError::NotVisible(id.clone())),
            Some(row) if !row.for_you => return Err(AckError::NotForYou(id.clone())),
            Some(_) => {}
        }
    }
    sqlx::query!(
        r#"update "delivery"
           set "acknowledged_at" = coalesce("acknowledged_at", $3),
               "seen_at" = coalesce("seen_at", $3),
               "emoji" = $4
           where "member_id" = $1
             and "message_seq" in (select "seq" from "message"
                                   where "id" in (select "value" from json_each($2)))"#,
        member_id,
        ids_json,
        now.to_sqlx(),
        emoji,
    )
    .execute(conn)
    .await
    .context("acknowledging")?;
    Ok(())
}

/// Marks everything pending for `member_id` as seen: `read` has just returned it.
pub(crate) async fn mark_pending_seen(
    conn: &mut SqliteConnection,
    now: Timestamp,
    member_id: &str,
) -> Result<()> {
    sqlx::query!(
        r#"update "delivery" set "seen_at" = $2
           where "member_id" = $1 and "acknowledged_at" is null and "seen_at" is null"#,
        member_id,
        now.to_sqlx(),
    )
    .execute(conn)
    .await
    .context("marking the pending messages seen")?;
    Ok(())
}

/// Marks the messages with these ids that are for `member_id` as seen: `read(ids)` has just
/// returned them.
pub(crate) async fn mark_seen(
    conn: &mut SqliteConnection,
    now: Timestamp,
    member_id: &str,
    ids: &[String],
) -> Result<()> {
    let ids_json = serde_json::to_string(ids).context("writing the ids")?;
    sqlx::query!(
        r#"update "delivery" set "seen_at" = $3
           where "member_id" = $1 and "seen_at" is null
             and "message_seq" in (select "seq" from "message"
                                   where "id" in (select "value" from json_each($2)))"#,
        member_id,
        ids_json,
        now.to_sqlx(),
    )
    .execute(conn)
    .await
    .context("marking the messages seen")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::check_emoji;

    #[test]
    fn one_emoji_is_accepted_whatever_it_is_made_of() {
        for emoji in ["👀", "✅", "🙅", "👍🏽", "🇸🇪", "👨‍👩‍👧", "1️⃣", "❤️", " 👀 "]
        {
            assert!(check_emoji(emoji).is_ok(), "{emoji:?}");
        }
    }

    #[test]
    fn the_unqualified_and_fully_qualified_forms_are_the_same_emoji() {
        assert_eq!(check_emoji("\u{1f43f}").unwrap(), "\u{1f43f}\u{fe0f}");
        assert_eq!(
            check_emoji("\u{1f43f}\u{fe0f}").unwrap(),
            "\u{1f43f}\u{fe0f}"
        );
    }

    #[test]
    fn anything_but_one_emoji_is_invalid() {
        for text in [
            "",
            " ",
            "a",
            "1",
            "#",
            "ok",
            "👀👀",
            "👀 ok",
            "ok 👀",
            "👀\n✅",
            "👀x",
            "\u{200d}",
            "\u{fe0f}",
            "👍🏽👍🏽",
        ] {
            let error = check_emoji(text).unwrap_err();
            assert!(
                matches!(error, crate::message::CheckError::Invalid(_)),
                "{text:?}"
            );
        }
    }
}
