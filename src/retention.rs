//! Retention (spec section 10): the task that removes what has aged out, and its repository.
//!
//! A message is removed once it is older than the retention and is not pending for anyone: a
//! message that is still for a member, with no acknowledgement and no reply, stays however old it
//! is, so nobody loses something they haven't dealt with. Members, their status and their
//! authority are never touched. Removing a message takes its tags, mentions and deliveries with
//! it (foreign keys), and its words from the search index (a trigger); a private group that no
//! message belongs to any more goes too. Replies keep their thread's id when the root is gone.
//!
//! The age is compared as an instant, with `unixepoch(.., 'subsec')`, never as the text it is
//! stored as, which doesn't sort by time (`docs/plan.md`).
//!
//! Rows go in batches, one transaction each, so a long backlog never holds the write lock for
//! long and members keep sending in between.

use std::time::Duration;

use anyhow::{Context, Result};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::{SqliteConnection, SqlitePool};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

use crate::clock::Clock;
use crate::config::Retention;

/// How often a pass runs: the spec says every few minutes. The first runs as `serve` starts.
const INTERVAL: Duration = Duration::from_mins(5);

/// How many messages one transaction removes.
const BATCH: i64 = 500;

/// What a pass removed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Removed {
    pub(crate) messages: u64,
    pub(crate) groups: u64,
}

/// Starts the retention task, which stops when `shutdown` is cancelled. `forever` has none: the
/// handle is `None` and nothing is ever removed.
pub(crate) fn start(
    pool: SqlitePool,
    clock: Clock,
    retention: Retention,
    shutdown: CancellationToken,
) -> Option<JoinHandle<()>> {
    let Retention::For(keep) = retention else {
        return None;
    };
    Some(tokio::spawn(run(pool, clock, keep, shutdown)))
}

/// A pass now, then one every [`INTERVAL`], until `shutdown`.
async fn run(pool: SqlitePool, clock: Clock, keep: Duration, shutdown: CancellationToken) {
    let mut ticks = tokio::time::interval(INTERVAL);
    // A pass that overruns its slot delays the next one instead of running them back to back.
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = shutdown.cancelled() => return,
            _ = ticks.tick() => {}
        }
        let Some(cutoff) = cutoff(clock.now(), keep) else {
            continue;
        };
        match pass(&pool, cutoff, BATCH, &shutdown).await {
            Ok(removed) if removed != Removed::default() => report(removed, keep),
            Ok(_) => {}
            // The next pass tries again; a failed one must not stop the board.
            Err(error) => tracing::error!(error = %format!("{error:#}"), "retention failed"),
        }
    }
}

/// The activity line for a pass that removed something.
fn report(removed: Removed, keep: Duration) {
    let Removed { messages, groups } = removed;
    let older = Retention::For(keep);
    let (m, g) = (plural(messages, "message"), plural(groups, "private group"));
    tracing::info!(
        target: "activity",
        tool = "retention",
        messages,
        groups,
        "board  retention removed {m} and {g} past {older}"
    );
}

/// `1 message`, `2 messages`.
fn plural(count: u64, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// The instant before which a message has aged out, or `None` when `keep` reaches back past what
/// a timestamp can say, so nothing has.
fn cutoff(now: Timestamp, keep: Duration) -> Option<Timestamp> {
    let keep = SignedDuration::try_from(keep).ok()?;
    now.checked_sub(keep).ok()
}

/// One pass: removes the expired messages in batches of at most `batch`, then the private groups
/// left with none, then gives the freed pages back to the file. Stops after the batch in hand
/// when `shutdown` is cancelled.
pub(crate) async fn pass(
    pool: &SqlitePool,
    cutoff: Timestamp,
    batch: i64,
    shutdown: &CancellationToken,
) -> Result<Removed> {
    let mut removed = Removed::default();
    loop {
        // The write lock first, as everything that writes does.
        let mut tx = pool.begin_with("begin immediate").await?;
        let count = delete_expired(&mut tx, cutoff, batch).await?;
        tx.commit().await?;
        removed.messages += count;
        if i64::try_from(count).is_ok_and(|count| count < batch) || shutdown.is_cancelled() {
            break;
        }
        // Let a waiting writer take its turn between batches.
        tokio::task::yield_now().await;
    }
    let mut tx = pool.begin_with("begin immediate").await?;
    removed.groups = delete_unused_groups(&mut tx).await?;
    tx.commit().await?;
    if removed != Removed::default() {
        let mut conn = pool.acquire().await?;
        give_back_space(&mut conn).await?;
    }
    Ok(removed)
}

/// Removes up to `batch` messages sent before `cutoff` that are not pending for anyone, and
/// returns how many.
async fn delete_expired(conn: &mut SqliteConnection, cutoff: Timestamp, batch: i64) -> Result<u64> {
    let removed = sqlx::query!(
        r#"delete from "message" where "seq" in (
               select m."seq" from "message" m
               where unixepoch(m."sent_at", 'subsec') < unixepoch($1, 'subsec')
                 and not exists (select 1 from "delivery" d
                                 where d."message_seq" = m."seq" and d."acknowledged_at" is null)
               limit $2)"#,
        cutoff.to_sqlx(),
        batch
    )
    .execute(conn)
    .await
    .context("removing the expired messages")?;
    Ok(removed.rows_affected())
}

/// Removes the private groups no message belongs to, and returns how many. A group is a fixed set
/// of members and is made again, the same, when someone writes to it again.
async fn delete_unused_groups(conn: &mut SqliteConnection) -> Result<u64> {
    let removed = sqlx::query!(
        r#"delete from "private_group"
           where not exists (select 1 from "message" m where m."group_id" = "private_group"."id")"#
    )
    .execute(conn)
    .await
    .context("removing the unused private groups")?;
    Ok(removed.rows_affected())
}

/// Returns the pages the removed rows freed to the file system. It needs the file to be in
/// incremental auto-vacuum mode (`db.rs`); in any other mode it does nothing.
async fn give_back_space(conn: &mut SqliteConnection) -> Result<()> {
    sqlx::query!("pragma incremental_vacuum")
        .execute(conn)
        .await
        .context("giving back the freed space")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jiff::Timestamp;
    use sqlx::{SqliteConnection, SqlitePool};
    use tokio_util::sync::CancellationToken;

    use super::{Removed, cutoff, pass, plural, start};
    use crate::clock::Clock;
    use crate::config::{Limits, Retention};
    use crate::delivery;
    use crate::member::{self, Member};
    use crate::message::{self, Draft};
    use crate::search;

    fn at(instant: &str) -> Timestamp {
        Clock::frozen(instant).now()
    }

    /// The cutoff of a pass made at `2026-12-17T10:00:00Z` that keeps seven days.
    fn cutoff_of_the_week() -> Timestamp {
        at("2026-12-10T10:00:00Z")
    }

    async fn member(pool: &SqlitePool, name: &str) -> Member {
        let mut conn = pool.acquire().await.unwrap();
        member::add(&mut conn, at("2026-12-01T00:00:00Z"), Some(name), false)
            .await
            .unwrap()
            .0
    }

    fn draft(short: &str, full: Option<&str>, tags: &[&str]) -> Draft {
        let tags = tags.iter().map(|&tag| tag.to_owned()).collect();
        message::check_draft(&Limits::default(), short, full, tags).unwrap()
    }

    /// Sends a public message at `instant`; its id.
    async fn send_at(
        conn: &mut SqliteConnection,
        instant: &str,
        author: &Member,
        draft: &Draft,
    ) -> String {
        let sent = message::send(conn, at(instant), author, draft).await;
        sent.unwrap().message.id
    }

    fn to(draft: Draft, author: &Member, to: &[&Member]) -> Draft {
        let to = to.iter().map(|member| member.id.clone()).collect();
        draft
            .addressed(&Limits::default(), &author.id, Some(to), None)
            .unwrap()
    }

    async fn run_pass(pool: &SqlitePool, cutoff: Timestamp, batch: i64) -> Removed {
        pass(pool, cutoff, batch, &CancellationToken::new())
            .await
            .unwrap()
    }

    async fn count(pool: &SqlitePool, table: Table) -> i64 {
        let mut conn = pool.acquire().await.unwrap();
        match table {
            Table::Message => sqlx::query_scalar!(r#"select count(*) from "message""#),
            Table::Tag => sqlx::query_scalar!(r#"select count(*) from "message_tag""#),
            Table::Mention => sqlx::query_scalar!(r#"select count(*) from "message_mention""#),
            Table::Delivery => sqlx::query_scalar!(r#"select count(*) from "delivery""#),
            Table::Group => sqlx::query_scalar!(r#"select count(*) from "private_group""#),
            Table::GroupMember => {
                sqlx::query_scalar!(r#"select count(*) from "private_group_member""#)
            }
            Table::Member => sqlx::query_scalar!(r#"select count(*) from "member""#),
        }
        .fetch_one(&mut *conn)
        .await
        .unwrap()
    }

    #[derive(Clone, Copy)]
    enum Table {
        Message,
        Tag,
        Mention,
        Delivery,
        Group,
        GroupMember,
        Member,
    }

    /// How many messages the index finds for `word`, as the owner of every message.
    async fn indexed(pool: &SqlitePool, word: &str) -> i64 {
        let mut conn = pool.acquire().await.unwrap();
        let search = search::check(&Limits::default(), word, None, None, None, None).unwrap();
        sqlx::query_scalar!(
            r#"select count(*) from "message_search" where "message_search" match $1"#,
            search.expression
        )
        .fetch_one(&mut *conn)
        .await
        .unwrap()
    }

    /// The index agrees with the messages: SQLite's own check for an external-content table.
    async fn index_is_consistent(pool: &SqlitePool) {
        sqlx::query!(
            r#"insert into "message_search" ("message_search", "rank")
               values ('integrity-check', 1)"#
        )
        .execute(pool)
        .await
        .unwrap();
    }

    #[test]
    fn the_retention_line_says_one_message_and_several_messages() {
        assert_eq!(plural(0, "private group"), "0 private groups");
        assert_eq!(plural(1, "message"), "1 message");
        assert_eq!(plural(2, "message"), "2 messages");
    }

    #[test]
    fn the_cutoff_is_the_retention_before_now_and_none_when_that_is_out_of_range() {
        let now = at("2026-12-17T10:00:00Z");
        let week = Duration::from_hours(7 * 24);
        assert_eq!(cutoff(now, week), Some(cutoff_of_the_week()));
        assert_eq!(
            cutoff(now, Duration::from_secs(1)),
            Some(at("2026-12-17T09:59:59Z"))
        );
        assert_eq!(cutoff(now, Duration::MAX), None);
        assert_eq!(cutoff(now, Duration::from_hours(24 * 365 * 100_000)), None);
    }

    #[sqlx::test]
    async fn an_acknowledged_message_past_retention_is_gone_with_all_that_hung_on_it(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();
        let (a, b) = (member(&pool, "a").await, member(&pool, "b").await);
        let note = draft(
            &format!("ping @{} about zebras", b.id),
            Some("quagga"),
            &["x", "y"],
        );
        let id = send_at(&mut conn, "2026-12-01T10:00:00Z", &a, &note).await;
        delivery::acknowledge(&mut conn, at("2026-12-02T10:00:00Z"), &b.id, &[id], None)
            .await
            .unwrap();
        assert_eq!(indexed(&pool, "zebra").await, 1);
        assert_eq!(indexed(&pool, "quagga").await, 1);

        let removed = run_pass(&pool, cutoff_of_the_week(), 500).await;

        assert_eq!(
            removed,
            Removed {
                messages: 1,
                groups: 0
            }
        );
        for table in [Table::Message, Table::Tag, Table::Mention, Table::Delivery] {
            assert_eq!(count(&pool, table).await, 0);
        }
        assert_eq!(indexed(&pool, "zebra").await, 0);
        assert_eq!(indexed(&pool, "quagga").await, 0);
        index_is_consistent(&pool).await;
    }

    #[sqlx::test]
    async fn a_message_still_pending_for_someone_stays_however_old_until_it_is_handled(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();
        let (a, b, c) = (
            member(&pool, "a").await,
            member(&pool, "b").await,
            member(&pool, "c").await,
        );
        let both = draft(&format!("@{} @{} zebras", b.id, c.id), None, &["x"]);
        let id = send_at(&mut conn, "2026-11-01T10:00:00Z", &a, &both).await;
        // One of the two has dealt with it; the other hasn't.
        delivery::acknowledge(
            &mut conn,
            at("2026-11-02T10:00:00Z"),
            &b.id,
            std::slice::from_ref(&id),
            None,
        )
        .await
        .unwrap();

        let removed = run_pass(&pool, cutoff_of_the_week(), 500).await;

        assert_eq!(removed, Removed::default());
        assert_eq!(count(&pool, Table::Message).await, 1);
        assert_eq!(count(&pool, Table::Tag).await, 1);
        assert_eq!(count(&pool, Table::Delivery).await, 2);
        assert_eq!(indexed(&pool, "zebra").await, 1);

        delivery::acknowledge(
            &mut conn,
            at("2026-12-16T10:00:00Z"),
            &c.id,
            &[id],
            Some("✅"),
        )
        .await
        .unwrap();
        let removed = run_pass(&pool, cutoff_of_the_week(), 500).await;
        assert_eq!(removed.messages, 1);
        assert_eq!(count(&pool, Table::Message).await, 0);
    }

    #[sqlx::test]
    async fn a_question_a_reply_has_acknowledged_goes_and_the_answer_pending_for_its_asker_stays(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();
        let (a, b) = (member(&pool, "a").await, member(&pool, "b").await);
        let asked = to(draft("old question", None, &[]), &a, &[&b]);
        let question = send_at(&mut conn, "2026-12-01T10:00:00Z", &a, &asked).await;
        let answer = draft("old answer", None, &[])
            .addressed(&Limits::default(), &b.id, None, Some(question))
            .unwrap();
        send_at(&mut conn, "2026-12-01T11:00:00Z", &b, &answer).await;

        let removed = run_pass(&pool, cutoff_of_the_week(), 500).await;

        assert_eq!(removed.messages, 1);
        let left = sqlx::query_scalar!(r#"select "short" from "message""#)
            .fetch_all(&mut *conn)
            .await
            .unwrap();
        assert_eq!(left, ["old answer"]);
    }

    #[sqlx::test]
    async fn a_message_inside_the_retention_stays_and_the_boundary_is_by_instant_not_text(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();
        let a = member(&pool, "a").await;
        let cutoff = cutoff_of_the_week();
        // As text `10:00:00.001Z` sorts before `10:00:00Z`, but it is 1 ms after the cutoff.
        for (instant, short) in [
            ("2026-12-10T09:59:59.999Z", "just before"),
            ("2026-12-10T10:00:00Z", "exactly at"),
            ("2026-12-10T10:00:00.001Z", "just after"),
            ("2026-12-17T09:00:00Z", "recent"),
        ] {
            send_at(&mut conn, instant, &a, &draft(short, None, &[])).await;
        }

        let removed = run_pass(&pool, cutoff, 500).await;

        assert_eq!(removed.messages, 1);
        let left = sqlx::query_scalar!(r#"select "short" from "message" order by "seq""#)
            .fetch_all(&mut *conn)
            .await
            .unwrap();
        assert_eq!(left, ["exactly at", "just after", "recent"]);
        assert_eq!(indexed(&pool, "before").await, 0);
        assert_eq!(indexed(&pool, "recent").await, 1);
    }

    #[sqlx::test]
    async fn many_messages_go_in_batches_and_the_newer_ones_stay(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let a = member(&pool, "a").await;
        for n in 0..5 {
            send_at(
                &mut conn,
                "2026-12-01T10:00:00Z",
                &a,
                &draft(&format!("old {n}"), None, &[]),
            )
            .await;
        }
        send_at(
            &mut conn,
            "2026-12-16T10:00:00Z",
            &a,
            &draft("new", None, &[]),
        )
        .await;

        let removed = run_pass(&pool, cutoff_of_the_week(), 2).await;

        assert_eq!(removed.messages, 5);
        assert_eq!(count(&pool, Table::Message).await, 1);
        index_is_consistent(&pool).await;
    }

    #[sqlx::test]
    async fn a_cancelled_pass_stops_after_the_batch_in_hand(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let a = member(&pool, "a").await;
        for n in 0..5 {
            send_at(
                &mut conn,
                "2026-12-01T10:00:00Z",
                &a,
                &draft(&format!("old {n}"), None, &[]),
            )
            .await;
        }
        let stopped = CancellationToken::new();
        stopped.cancel();

        let removed = pass(&pool, cutoff_of_the_week(), 2, &stopped)
            .await
            .unwrap();

        assert_eq!(removed.messages, 2);
        assert_eq!(count(&pool, Table::Message).await, 3);
    }

    #[sqlx::test]
    async fn a_pass_on_an_empty_board_removes_nothing(pool: SqlitePool) {
        assert_eq!(
            run_pass(&pool, cutoff_of_the_week(), 500).await,
            Removed::default()
        );
        assert_eq!(count(&pool, Table::Message).await, 0);
    }

    #[sqlx::test]
    async fn members_are_never_removed_with_their_messages(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let a = member(&pool, "a").await;
        crate::status::replace(&mut conn, &a.id, &["editing".to_owned()])
            .await
            .unwrap();
        send_at(
            &mut conn,
            "2026-12-01T10:00:00Z",
            &a,
            &draft("old", None, &[]),
        )
        .await;

        run_pass(&pool, cutoff_of_the_week(), 500).await;

        assert_eq!(count(&pool, Table::Message).await, 0);
        assert_eq!(count(&pool, Table::Member).await, 1);
        assert_eq!(
            crate::status::of(&mut conn, &a.id).await.unwrap(),
            ["editing"]
        );
    }

    #[sqlx::test]
    async fn a_private_group_with_no_messages_left_is_removed_and_one_still_used_stays(
        pool: SqlitePool,
    ) {
        let mut conn = pool.acquire().await.unwrap();
        let (a, b, c) = (
            member(&pool, "a").await,
            member(&pool, "b").await,
            member(&pool, "c").await,
        );
        for (instant, to_whom) in [
            ("2026-12-01T10:00:00Z", &b),
            ("2026-12-02T10:00:00Z", &b),
            ("2026-12-01T10:00:00Z", &c),
        ] {
            let note = to(draft("old note", None, &[]), &a, &[to_whom]);
            let id = send_at(&mut conn, instant, &a, &note).await;
            delivery::acknowledge(
                &mut conn,
                at("2026-12-03T10:00:00Z"),
                &to_whom.id,
                &[id],
                None,
            )
            .await
            .unwrap();
        }
        // A fresh message keeps the group of `a` and `b`.
        let fresh = to(draft("fresh note", None, &[]), &a, &[&b]);
        send_at(&mut conn, "2026-12-16T10:00:00Z", &a, &fresh).await;
        assert_eq!(count(&pool, Table::Group).await, 2);

        let removed = run_pass(&pool, cutoff_of_the_week(), 500).await;

        assert_eq!(
            removed,
            Removed {
                messages: 3,
                groups: 1
            }
        );
        assert_eq!(count(&pool, Table::Group).await, 1);
        assert_eq!(count(&pool, Table::GroupMember).await, 2);
        // Writing to the removed set again just makes it again.
        let again = to(draft("hello again", None, &[]), &a, &[&c]);
        send_at(&mut conn, "2026-12-17T10:00:00Z", &a, &again).await;
        assert_eq!(count(&pool, Table::Group).await, 2);
    }

    #[sqlx::test]
    async fn a_reply_outlives_its_removed_root_with_the_thread_it_had(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let a = member(&pool, "a").await;
        let root = send_at(
            &mut conn,
            "2026-12-01T10:00:00Z",
            &a,
            &draft("root", None, &[]),
        )
        .await;
        let reply = draft("reply", None, &[])
            .addressed(&Limits::default(), &a.id, None, Some(root.clone()))
            .unwrap();
        send_at(&mut conn, "2026-12-16T10:00:00Z", &a, &reply).await;

        run_pass(&pool, cutoff_of_the_week(), 500).await;

        let left = sqlx::query!(r#"select "thread_id", "reply_to_id" from "message""#)
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        assert_eq!(left.thread_id, root);
        assert_eq!(left.reply_to_id.as_deref(), Some(root.as_str()));
    }

    #[sqlx::test]
    async fn forever_has_no_task_and_so_removes_nothing(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let a = member(&pool, "a").await;
        send_at(
            &mut conn,
            "1999-01-01T00:00:00Z",
            &a,
            &draft("ancient", None, &[]),
        )
        .await;
        let clock = Clock::frozen("2026-12-17T10:00:00Z");

        let task = start(
            pool.clone(),
            clock,
            Retention::Forever,
            CancellationToken::new(),
        );

        assert!(task.is_none());
        assert_eq!(count(&pool, Table::Message).await, 1);
    }

    #[sqlx::test]
    async fn the_task_runs_a_pass_when_it_starts_and_stops_when_cancelled(pool: SqlitePool) {
        let mut conn = pool.acquire().await.unwrap();
        let a = member(&pool, "a").await;
        send_at(
            &mut conn,
            "2026-12-01T10:00:00Z",
            &a,
            &draft("old", None, &[]),
        )
        .await;
        send_at(
            &mut conn,
            "2026-12-16T10:00:00Z",
            &a,
            &draft("new", None, &[]),
        )
        .await;
        let clock = Clock::frozen("2026-12-17T10:00:00Z");
        let week = Retention::For(Duration::from_hours(7 * 24));
        let shutdown = CancellationToken::new();

        let task = start(pool.clone(), clock, week, shutdown.clone()).unwrap();
        let waiting = async {
            while count(&pool, Table::Message).await > 1 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), waiting)
            .await
            .expect("the first pass removes the old message");
        shutdown.cancel();

        tokio::time::timeout(Duration::from_secs(10), task)
            .await
            .expect("the task stops when cancelled")
            .unwrap();
        assert_eq!(count(&pool, Table::Message).await, 1);
    }
}
