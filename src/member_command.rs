//! `choreography member ...`: managing the members from the command line.
//!
//! The result of a command goes to stdout, so a script can read it; confirmations and notes go
//! to stderr.

use std::io::Write;
use std::path::Path;

use anyhow::{Result, bail};
use comfy_table::{ContentArrangement, Table, presets};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::SqliteConnection;

use crate::cli::{MemberAction, MemberArgs, Toggle};
use crate::clock::Clock;
use crate::config::Config;
use crate::credential::Token;
use crate::member::{self, Member};
use crate::{db, theme};

pub(crate) async fn run(args: &MemberArgs, config_path: &Path) -> Result<()> {
    let config = Config::load(config_path, &args.db)?;
    let pool = db::open(&config.db).await?;
    let mut conn = pool.acquire().await?;
    let clock = Clock::System;
    let result = match &args.action {
        MemberAction::Add {
            name,
            authority,
            json,
        } => add(&mut conn, clock, name.as_deref(), *authority, *json).await,
        MemberAction::List { json } => list(&mut conn, *json).await,
        MemberAction::Remove { id } => remove(&mut conn, id).await,
        MemberAction::Token { id, json } => token(&mut conn, id, *json).await,
        MemberAction::Authority { id, state } => authority(&mut conn, id, *state).await,
    };
    // Closing checkpoints the write-ahead log, so the file is whole when the command ends.
    drop(conn);
    pool.close().await;
    result
}

/// What `member add --json` prints: the member and the one time its token is shown.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Added<'a> {
    #[serde(flatten)]
    member: &'a Member,
    token: &'a str,
}

/// What `member token --json` prints.
#[derive(Serialize)]
struct Issued<'a> {
    id: &'a str,
    token: &'a str,
}

async fn add(
    conn: &mut SqliteConnection,
    clock: Clock,
    name: Option<&str>,
    authority: bool,
    json: bool,
) -> Result<()> {
    let (member, token) = member::add(conn, clock.now(), name, authority).await?;
    if json {
        print_json(&Added {
            member: &member,
            token: token.expose(),
        })?;
    } else {
        print_secret(&member.id, &token)?;
    }
    note_shown_once()
}

async fn list(conn: &mut SqliteConnection, json: bool) -> Result<()> {
    let members = member::list(conn).await?;
    if json {
        return print_json(&members);
    }
    if members.is_empty() {
        writeln!(
            anstream::stderr(),
            "No members yet. Add one with {}.",
            theme::paint(theme::INFO, "choreography member add")
        )?;
        return Ok(());
    }
    writeln!(anstream::stdout(), "{}", members_table(&members))?;
    Ok(())
}

async fn remove(conn: &mut SqliteConnection, id: &str) -> Result<()> {
    if !member::remove(conn, Clock::System.now(), id).await? {
        bail!("no member {id}");
    }
    done(&format!("Removed {id}"))
}

async fn token(conn: &mut SqliteConnection, id: &str, json: bool) -> Result<()> {
    let Some(token) = member::rotate_token(conn, id).await? else {
        bail!("no member {id}");
    };
    if json {
        print_json(&Issued {
            id,
            token: token.expose(),
        })?;
    } else {
        print_secret(id, &token)?;
    }
    note_shown_once()
}

async fn authority(conn: &mut SqliteConnection, id: &str, state: Toggle) -> Result<()> {
    let on = matches!(state, Toggle::On);
    if !member::set_authority(conn, id, on).await? {
        bail!("no member {id}");
    }
    done(&format!(
        "{id} is {} an authority",
        if on { "now" } else { "no longer" }
    ))
}

/// A table of members that fits the terminal's width, wrapping the name first.
fn members_table(members: &[Member]) -> Table {
    let mut table = Table::new();
    table
        .load_style(presets::NOTHING)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(
            ["ID", "NAME", "AUTHORITY", "CREATED", "LAST SEEN"]
                .map(|title| theme::paint(theme::HEADING, title)),
        );
    for column in table.column_iter_mut() {
        column.set_padding((0, 2));
    }
    for member in members {
        table.add_row([
            theme::paint(theme::INFO, &member.id),
            member
                .name
                .clone()
                .unwrap_or_else(|| theme::paint(theme::MUTED, "-")),
            if member.authority {
                theme::paint(theme::GOOD, "yes")
            } else {
                theme::paint(theme::MUTED, "no")
            },
            instant(member.created_at),
            member
                .last_seen
                .map_or_else(|| theme::paint(theme::MUTED, "never"), instant),
        ]);
    }
    // No padding after the last column, so no line ends in spaces.
    if let Some(column) = table.column_mut(4) {
        column.set_padding((0, 0));
    }
    table
}

/// An instant for people: UTC, to the minute.
fn instant(at: Timestamp) -> String {
    at.strftime("%Y-%m-%d %H:%MZ").to_string()
}

/// The id and the token, labelled, on stdout.
fn print_secret(id: &str, token: &Token) -> Result<()> {
    let mut out = anstream::stdout();
    writeln!(out, "{}  {id}", theme::paint(theme::MUTED, "id   "))?;
    writeln!(
        out,
        "{}  {}",
        theme::paint(theme::MUTED, "token"),
        token.expose()
    )?;
    Ok(())
}

fn note_shown_once() -> Result<()> {
    writeln!(
        anstream::stderr(),
        "{} The token is shown only this once; keep it somewhere safe.",
        theme::paint(theme::WARN, "!")
    )?;
    Ok(())
}

fn done(text: &str) -> Result<()> {
    writeln!(
        anstream::stderr(),
        "{} {text}",
        theme::paint(theme::GOOD, "✓")
    )?;
    Ok(())
}

fn print_json(value: &impl Serialize) -> Result<()> {
    writeln!(anstream::stdout(), "{}", serde_json::to_string(value)?)?;
    Ok(())
}
