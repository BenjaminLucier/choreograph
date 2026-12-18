//! The console's TypeScript types, written from the Rust ones so the two can't drift apart.
//!
//! `web/src/api/types.gen.ts` holds the declaration of every type the stream carries. The test
//! below writes what the Rust types say and fails when the committed file differs; `just types`
//! rewrites the file (`CHOREOGRAPHY_WRITE_TYPES=1`), and `just check` runs the test, so a stale
//! file never lands.

use std::fs;
use std::path::Path;

use ts_rs::{Config, TS};

use super::api::{
    InboxCounts, MemberDetail, MessageDetail, MessagePage, Problem, Thread, ThreadMessage,
    ThreadPage, ThreadSummary,
};
use super::overview::Overview;
use super::stream::{MemberView, Update};
use crate::delivery::{Acknowledgement, Receipt, State};
use crate::events::Event;
use crate::message::{Author, Message};

const FILE: &str = "web/src/api/types.gen.ts";

fn generated() -> String {
    // Counts are small: a plain number, not a bigint.
    let cfg = Config::new().with_large_int("number");
    let mut out = String::from(
        "// Generated from the Rust types by `just types` (src/web/types.rs). Do not edit.\n\n",
    );
    let declarations = [
        Author::decl(&cfg),
        Message::decl(&cfg),
        MemberView::decl(&cfg),
        Overview::decl(&cfg),
        Update::decl(&cfg),
        Event::decl(&cfg),
        State::decl(&cfg),
        Receipt::decl(&cfg),
        Acknowledgement::decl(&cfg),
        MessageDetail::decl(&cfg),
        ThreadMessage::decl(&cfg),
        Thread::decl(&cfg),
        InboxCounts::decl(&cfg),
        MemberDetail::decl(&cfg),
        MessagePage::decl(&cfg),
        ThreadSummary::decl(&cfg),
        ThreadPage::decl(&cfg),
        Problem::decl(&cfg),
    ];
    for declaration in declarations {
        out.push_str("export ");
        out.push_str(&declaration);
        out.push_str("\n\n");
    }
    out.push_str(
        "/** Everything the stream says: what `Update` and `BoardEvent` describe. */\n\
         export type StreamEvent = Update | BoardEvent;\n",
    );
    out
}

#[test]
fn the_committed_typescript_types_are_what_the_rust_types_say() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FILE);
    let want = generated();
    if std::env::var_os("CHOREOGRAPHY_WRITE_TYPES").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &want).unwrap();
        return;
    }
    let have = fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        have == want,
        "{FILE} is out of date: run `just types` and commit the result"
    );
}
