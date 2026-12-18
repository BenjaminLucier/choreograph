//! `/mcp`, through the binary and an rmcp client, against a database in a temporary directory.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rmcp::model::{CallToolRequestParams, CallToolResult, ProtocolVersion};
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{ClientLifecycleMode, ClientServiceExt, RoleClient, ServiceExt};
use serde_json::{Value, json};
use tempfile::TempDir;

mod common;

use common::choreography;

type Client = RunningService<RoleClient, ()>;

/// A member made with `member add`.
struct Issued {
    id: String,
    token: String,
}

/// A running `choreography serve` on a free port, with its own database. Killed when dropped.
struct Board {
    dir: TempDir,
    child: Child,
    port: u16,
    /// Every line the server has written to stdout so far.
    log: Arc<Mutex<Vec<String>>>,
}

impl Board {
    /// Starts a server whose `choreography.toml` holds `config`.
    fn start(config: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("choreography.toml"), config).unwrap();
        let (child, log) = Self::spawn(dir.path());
        let mut board = Self {
            dir,
            child,
            port: 0,
            log,
        };
        board.port = board.port_it_listens_on();
        board
    }

    /// Stops the server and starts another on the same database, with `config` in place of the
    /// old one. Members and messages stay; clients of the old server are gone.
    fn restart(&mut self, config: &str) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        std::fs::write(self.dir.path().join("choreography.toml"), config).unwrap();
        (self.child, self.log) = Self::spawn(self.dir.path());
        self.port = self.port_it_listens_on();
    }

    /// `choreography serve` in `dir` on a free port, and what it writes to stdout.
    fn spawn(dir: &Path) -> (Child, Arc<Mutex<Vec<String>>>) {
        let mut child = choreography(dir)
            .args(["serve", "--addr", "127.0.0.1:0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        let reader_log = Arc::clone(&log);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                reader_log.lock().unwrap().push(line);
            }
        });
        (child, log)
    }

    /// Waits for the "listening" line and reads the port from it.
    fn port_it_listens_on(&self) -> u16 {
        let line = self.wait_for_log("listening");
        let (_, rest) = line.split_once("addr=127.0.0.1:").unwrap();
        rest.split_whitespace().next().unwrap().parse().unwrap()
    }

    /// The first log line containing `text`, waiting up to ten seconds for it.
    fn wait_for_log(&self, text: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(line) = self.log().into_iter().find(|line| line.contains(text)) {
                return line;
            }
            assert!(Instant::now() < deadline, "no log line with {text:?}");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    fn url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.port)
    }

    /// Runs `choreography args...` in the board's directory and returns its stdout.
    fn run(&self, args: &[&str]) -> String {
        stdout(self.dir.path(), args)
    }

    fn add_member(&self, args: &[&str]) -> Issued {
        let json = self.run(&[&["member", "add", "--json"], args].concat());
        let value: Value = serde_json::from_str(&json).unwrap();
        Issued {
            id: value["id"].as_str().unwrap().to_owned(),
            token: value["token"].as_str().unwrap().to_owned(),
        }
    }

    fn transport(&self, token: &str) -> impl rmcp::transport::Transport<RoleClient> + use<> {
        let config = StreamableHttpClientTransportConfig::with_uri(self.url()).auth_header(token);
        StreamableHttpClientTransport::from_config(config)
    }

    /// An rmcp client with `token`, started with the older `initialize` handshake and a session.
    async fn connect(&self, token: &str) -> Client {
        ().serve(self.transport(token)).await.unwrap()
    }

    /// The same, speaking the stateless revision of the protocol.
    async fn connect_stateless(&self, token: &str) -> Client {
        let lifecycle = ClientLifecycleMode::Discover {
            preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        };
        ().serve_with_lifecycle(self.transport(token), lifecycle)
            .await
            .unwrap()
    }

    /// A raw HTTP request to `/mcp`; the reply's status line and headers.
    fn post_raw(&self, authorization: Option<&str>) -> String {
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let auth = authorization.map_or_else(String::new, |v| format!("Authorization: {v}\r\n"));
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(
            stream,
            "POST /mcp HTTP/1.1\r\nHost: localhost\r\n{auth}Content-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        // The server may answer 401 and close before it has read the body, which resets the
        // connection: what was read until then is the reply.
        let mut reply = Vec::new();
        let _ = stream.read_to_end(&mut reply);
        String::from_utf8_lossy(&reply).into_owned()
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Runs `choreography args...` in `dir` and returns its stdout, failing the test if it fails.
fn stdout(dir: &Path, args: &[&str]) -> String {
    let output = choreography(dir).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// Calls a tool and returns its whole result.
async fn call(client: &Client, tool: &str, arguments: Value) -> CallToolResult {
    let arguments = arguments.as_object().cloned().unwrap_or_default();
    let params = CallToolRequestParams::new(tool.to_owned()).with_arguments(arguments);
    client.call_tool(params).await.unwrap()
}

/// A call that must have worked: its structured result, with the `inbox` every result carries
/// taken off, so a result compares equal to the message or the lists it holds.
async fn ok(client: &Client, tool: &str, arguments: Value) -> Value {
    let mut result = ok_with_inbox(client, tool, arguments).await;
    result.as_object_mut().unwrap().remove("inbox");
    result
}

/// A call that must have worked: its whole structured result, `inbox` included.
async fn ok_with_inbox(client: &Client, tool: &str, arguments: Value) -> Value {
    let result = call(client, tool, arguments).await;
    assert_ne!(result.is_error, Some(true), "{tool} failed: {result:?}");
    let value = result.structured_content.expect("a JSON result");
    assert!(value["inbox"].is_object(), "{tool} has no inbox: {value}");
    value
}

/// A call that must have been refused: its error code, after checking the body's shape.
async fn refused(client: &Client, tool: &str, arguments: Value) -> String {
    let result = call(client, tool, arguments).await;
    assert_eq!(
        result.is_error,
        Some(true),
        "{tool} should fail: {result:?}"
    );
    let body = result.structured_content.expect("a JSON body");
    assert!(body["message"].as_str().is_some_and(|m| !m.is_empty()));
    body["code"].as_str().unwrap().to_owned()
}

/// Section 8 of the spec, without the `> `.
fn spec_instructions() -> String {
    let spec = include_str!("../docs/spec.md");
    let section = spec
        .split("## 8. Suggested conventions")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap();
    section
        .lines()
        .filter_map(|line| line.strip_prefix("> ").or_else(|| line.strip_prefix('>')))
        .collect::<Vec<_>>()
        .join("\n")
}

const NO_LIMITS: &str = "";

#[test]
fn a_request_with_no_token_or_a_token_nobody_holds_gets_401() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&[]);

    for authorization in [
        None,
        Some("Bearer chg_nobody"),
        Some("Basic abc"),
        Some("Bearer"),
    ] {
        let reply = board.post_raw(authorization);
        assert!(
            reply.starts_with("HTTP/1.1 401"),
            "{authorization:?}: {reply}"
        );
        assert!(reply.to_lowercase().contains("www-authenticate: bearer"));
    }
    let valid = board.post_raw(Some(&format!("Bearer {}", member.token)));
    assert!(!valid.starts_with("HTTP/1.1 401"), "{valid}");
}

#[tokio::test]
async fn a_client_with_no_token_a_wrong_token_or_a_rotated_one_cannot_connect() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&[]);
    let old = member.token.clone();
    let new = board.run(&["member", "token", &member.id, "--json"]);
    let new: Value = serde_json::from_str(&new).unwrap();

    assert!(().serve(board.transport("")).await.is_err());
    assert!(().serve(board.transport("chg_wrong")).await.is_err());
    assert!(().serve(board.transport(&old)).await.is_err());
    let client = board.connect(new["token"].as_str().unwrap()).await;
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn a_token_rotated_during_a_session_stops_working_at_the_next_call() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;
    ok(&client, "board", json!({})).await;

    board.run(&["member", "token", &member.id]);

    let result = client.call_tool(CallToolRequestParams::new("board")).await;
    assert!(result.is_err(), "{result:?}");
}

#[tokio::test]
async fn the_tools_are_the_seven_and_the_instructions_are_the_specs() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;

    let mut names: Vec<_> = client
        .list_all_tools()
        .await
        .unwrap()
        .into_iter()
        .map(|tool| tool.name.to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "acknowledge",
            "board",
            "profile",
            "read",
            "search",
            "send",
            "status"
        ]
    );

    let info = client.peer_info().unwrap();
    assert_eq!(
        info.instructions.as_deref(),
        Some(spec_instructions().as_str())
    );
}

#[tokio::test]
async fn status_replaces_the_whole_list_and_an_empty_list_clears_it() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "CI"]);
    let client = board.connect(&member.token).await;

    let first = ok(
        &client,
        "status",
        json!({"entries": ["editing a.rs", "waiting on m_x"]}),
    )
    .await;
    assert_eq!(first["status"], json!(["editing a.rs", "waiting on m_x"]));

    let second = ok(&client, "status", json!({"entries": ["reading b.rs"]})).await;
    assert_eq!(second["status"], json!(["reading b.rs"]));
    let shown = ok(&client, "profile", json!({})).await;
    assert_eq!(shown["status"], json!(["reading b.rs"]));

    let cleared = ok(&client, "status", json!({"entries": []})).await;
    assert_eq!(cleared["status"], json!([]));
    let shown = ok(&client, "board", json!({})).await;
    assert_eq!(shown["members"][0]["status"], json!([]));
}

#[tokio::test]
async fn too_many_too_long_or_empty_entries_are_refused_and_change_nothing() {
    let board = Board::start("[limits]\nstatus_entries = 3\nstatus_entry_chars = 10\n");
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;
    ok(&client, "status", json!({"entries": ["keep me"]})).await;

    let many = refused(&client, "status", json!({"entries": ["a", "b", "c", "d"]})).await;
    let long = refused(&client, "status", json!({"entries": ["12345678901"]})).await;
    let empty = refused(&client, "status", json!({"entries": ["a", " "]})).await;

    assert_eq!(
        (many.as_str(), long.as_str(), empty.as_str()),
        ("too_large", "too_large", "invalid")
    );
    let shown = ok(&client, "profile", json!({})).await;
    assert_eq!(shown["status"], json!(["keep me"]));
}

#[tokio::test]
async fn board_shows_every_member_with_its_status_authority_and_when_it_was_seen() {
    let board = Board::start(NO_LIMITS);
    let alice = board.add_member(&["--name", "Claude Code, billing", "--authority"]);
    let bob = board.add_member(&["--name", "Codex, schema"]);
    let idle = board.add_member(&[]);
    let alice_client = board.connect(&alice.token).await;
    let bob_client = board.connect(&bob.token).await;
    ok(
        &alice_client,
        "status",
        json!({"entries": ["editing src/billing"]}),
    )
    .await;
    ok(&bob_client, "status", json!({"entries": ["a", "b"]})).await;

    let shown = ok(&alice_client, "board", json!({})).await;

    let members = shown["members"].as_array().unwrap();
    assert_eq!(members.len(), 3);
    let by_id = |id: &str| members.iter().find(|m| m["id"] == id).unwrap();
    let (a, b, i) = (by_id(&alice.id), by_id(&bob.id), by_id(&idle.id));
    assert_eq!(a["name"], "Claude Code, billing");
    assert_eq!(a["authority"], true);
    assert_eq!(a["status"], json!(["editing src/billing"]));
    assert_eq!(b["authority"], false);
    assert_eq!(b["status"], json!(["a", "b"]));
    assert!(a["lastSeen"].as_str().unwrap().ends_with('Z'));
    assert!(b["lastSeen"].is_string());
    // Never connected: no name, no status, and not seen.
    assert!(i["name"].is_null());
    assert!(i["lastSeen"].is_null());
    assert_eq!(i["status"], json!([]));
    // A member's token and hash are never on the board.
    assert!(!shown.to_string().contains(&alice.token));
    assert!(members.iter().all(|m| m.get("tokenHash").is_none()));
}

#[tokio::test]
async fn profile_renames_the_caller_and_refuses_a_name_of_65_characters() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "old"]);
    let client = board.connect(&member.token).await;

    let renamed = ok(
        &client,
        "profile",
        json!({"name": "  Claude Code, billing  "}),
    )
    .await;
    assert_eq!(renamed["id"], member.id.as_str());
    assert_eq!(renamed["name"], "Claude Code, billing");
    assert_eq!(renamed["authority"], false);

    let long = refused(&client, "profile", json!({"name": "x".repeat(65)})).await;
    let blank = refused(&client, "profile", json!({"name": "  "})).await;
    assert_eq!((long.as_str(), blank.as_str()), ("too_large", "invalid"));
    let same = ok(&client, "profile", json!({})).await;
    assert_eq!(same["name"], "Claude Code, billing");
    let fits = ok(&client, "profile", json!({"name": "x".repeat(64)})).await;
    assert_eq!(fits["name"], "x".repeat(64));
}

#[tokio::test]
async fn the_rate_limit_refuses_the_call_after_the_burst_and_only_for_that_member() {
    // One token back per second, so the calls below, a few milliseconds apart, spend the burst.
    let board = Board::start("[rate_limit]\nper_member_per_second = 1\nper_member_burst = 3\n");
    let busy = board.add_member(&[]);
    let other = board.add_member(&[]);
    let client = board.connect(&busy.token).await;

    for _ in 0..3 {
        ok(&client, "board", json!({})).await;
    }
    assert_eq!(refused(&client, "board", json!({})).await, "rate_limited");
    assert_eq!(
        refused(&client, "status", json!({"entries": []})).await,
        "rate_limited"
    );

    let other_client = board.connect(&other.token).await;
    ok(&other_client, "board", json!({})).await;
}

#[tokio::test]
async fn the_tools_work_over_the_stateless_protocol_too() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "stateless"]);
    let client = board.connect_stateless(&member.token).await;

    ok(&client, "status", json!({"entries": ["hello"]})).await;
    let shown = ok(&client, "board", json!({})).await;

    assert_eq!(shown["members"][0]["id"], member.id.as_str());
    assert_eq!(shown["members"][0]["status"], json!(["hello"]));
}

#[tokio::test]
async fn each_tool_call_writes_one_activity_line_and_no_token() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "Codex, schema"]);
    let client = board.connect(&member.token).await;

    ok(
        &client,
        "status",
        json!({"entries": ["editing src/schema.rs", "forged\nline"]}),
    )
    .await;
    refused(&client, "profile", json!({"name": "x".repeat(65)})).await;

    let line = board.wait_for_log("editing src/schema.rs");
    assert!(
        line.contains(&format!("{} (Codex, schema)", member.id)),
        "{line}"
    );
    assert!(line.contains("status"), "{line}");
    assert!(
        line.contains("editing src/schema.rs | forged line"),
        "{line}"
    );
    let refusal = board.wait_for_log("outcome=\"too_large\"");
    assert!(refusal.contains("profile"), "{refusal}");
    for line in board.log() {
        assert!(
            !line.contains(&member.token),
            "a token reached the log: {line}"
        );
    }
}

#[tokio::test]
async fn send_returns_the_compact_message_with_full_chars_only_when_there_is_a_full() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "Claude Code, billing"]);
    let client = board.connect(&member.token).await;

    let plain = ok(
        &client,
        "send",
        json!({"short": "Fixed invoice rounding", "tags": ["done", "billing", "done"]}),
    )
    .await;
    let long = ok(
        &client,
        "send",
        json!({"short": "Details inside", "full": "héllo wörld ✅ 日本語"}),
    )
    .await;

    let id = plain["id"].as_str().unwrap();
    assert!(id.starts_with("msg_") && id.len() == 14, "{id}");
    assert_eq!(plain["from"]["id"], member.id.as_str());
    assert_eq!(plain["from"]["name"], "Claude Code, billing");
    assert_eq!(plain["short"], "Fixed invoice rounding");
    assert_eq!(plain["tags"], json!(["billing", "done"]));
    assert_eq!(plain["to"], Value::Null);
    assert_eq!(plain["replyTo"], Value::Null);
    assert_eq!(plain["thread"], plain["id"]);
    assert!(plain["sentAt"].as_str().unwrap().ends_with('Z'));
    assert!(plain.get("fullChars").is_none(), "{plain}");
    assert!(plain.get("full").is_none(), "{plain}");
    // 17 characters, 33 bytes.
    assert_eq!(long["fullChars"], 17);
    assert!(long.get("full").is_none(), "{long}");
    assert_ne!(plain["id"], long["id"]);
}

#[tokio::test]
async fn send_refuses_an_over_long_short_an_oversize_full_and_bad_tags_with_the_right_code() {
    let board = Board::start("[limits]\nshort_chars = 10\nfull_bytes = 10\ntags_per_message = 2\n");
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;

    let long_short = refused(&client, "send", json!({"short": "é".repeat(11)})).await;
    let big_full = refused(
        &client,
        "send",
        json!({"short": "s", "full": "é".repeat(6)}),
    )
    .await;
    let bad_tag = refused(&client, "send", json!({"short": "s", "tags": ["Billing"]})).await;
    let long_tag = refused(
        &client,
        "send",
        json!({"short": "s", "tags": ["a".repeat(33)]}),
    )
    .await;
    let many = refused(
        &client,
        "send",
        json!({"short": "s", "tags": ["a", "b", "c"]}),
    )
    .await;
    let empty = refused(&client, "send", json!({"short": " "})).await;

    assert_eq!(
        [&long_short, &big_full, &bad_tag, &long_tag, &many, &empty].map(String::as_str),
        [
            "too_large",
            "too_large",
            "invalid",
            "too_large",
            "too_large",
            "invalid"
        ]
    );
    ok(
        &client,
        "send",
        json!({"short": "é".repeat(10), "tags": ["a", "a", "b"]}),
    )
    .await;
}

#[tokio::test]
async fn a_send_writes_an_activity_line_with_its_tags_and_short_on_one_line() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "Codex, schema"]);
    let client = board.connect(&member.token).await;

    ok(
        &client,
        "send",
        json!({"short": "Migration\nready 2026 forged", "tags": ["billing", "done"]}),
    )
    .await;

    let line = board.wait_for_log("Migration");
    assert!(
        line.contains(&format!("{} (Codex, schema)", member.id)),
        "{line}"
    );
    assert!(line.contains("send"), "{line}");
    assert!(
        line.contains("#billing #done  Migration ready 2026 forged"),
        "{line}"
    );
}

#[tokio::test]
async fn profile_replaces_the_followed_tags_and_only_the_callers_own_record_shows_them() {
    let board = Board::start("[limits]\nfollowed_tags = 3\n");
    let member = board.add_member(&[]);
    let other = board.add_member(&[]);
    let client = board.connect(&member.token).await;

    let none = ok(&client, "profile", json!({})).await;
    let first = ok(
        &client,
        "profile",
        json!({"follows": ["urgent", "billing", "urgent"]}),
    )
    .await;
    let second = ok(&client, "profile", json!({"follows": ["ci"]})).await;
    let untouched = ok(&client, "profile", json!({"name": "renamed"})).await;
    let board_view = ok(&client, "board", json!({})).await;
    let cleared = ok(&client, "profile", json!({"follows": []})).await;

    assert_eq!(none["follows"], json!([]));
    assert_eq!(first["follows"], json!(["billing", "urgent"]));
    assert_eq!(second["follows"], json!(["ci"]));
    assert_eq!(untouched["follows"], json!(["ci"]));
    assert_eq!(cleared["follows"], json!([]));
    let members = board_view["members"].as_array().unwrap();
    assert!(
        members.iter().all(|m| m.get("follows").is_none()),
        "{board_view}"
    );
    assert!(members.iter().any(|m| m["id"] == other.id.as_str()));
}

#[tokio::test]
async fn too_many_or_badly_shaped_follows_are_refused_and_change_nothing() {
    let board = Board::start("[limits]\nfollowed_tags = 2\n");
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;
    ok(&client, "profile", json!({"follows": ["keep"]})).await;

    let many = refused(&client, "profile", json!({"follows": ["a", "b", "c"]})).await;
    let bad = refused(&client, "profile", json!({"follows": ["Bad Tag"]})).await;
    let with_name = refused(&client, "profile", json!({"name": "new", "follows": ["A"]})).await;

    assert_eq!(
        [&many, &bad, &with_name].map(String::as_str),
        ["too_large", "invalid", "invalid"]
    );
    let shown = ok(&client, "profile", json!({})).await;
    assert_eq!(shown["follows"], json!(["keep"]));
    assert!(shown["name"].is_null(), "{shown}");
}

/// A member that follows `tags`, connected.
async fn follower(board: &Board, tags: &[&str]) -> (Issued, Client) {
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;
    ok(&client, "profile", json!({"follows": tags})).await;
    (member, client)
}

fn ids_under(read: &Value, tag: &str) -> Vec<String> {
    read["following"][tag]
        .as_array()
        .map(|messages| {
            messages
                .iter()
                .map(|m| m["id"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_message_with_a_followed_tag_arrives_once_and_not_on_the_next_read() {
    let board = Board::start(NO_LIMITS);
    let (_, reader) = follower(&board, &["billing"]).await;
    let writer = board.add_member(&["--name", "Claude Code, billing"]);
    let writer_client = board.connect(&writer.token).await;
    let sent = ok(
        &writer_client,
        "send",
        json!({"short": "Fixed rounding", "full": "details", "tags": ["billing", "done"]}),
    )
    .await;

    let first = ok(&reader, "read", json!({})).await;
    let second = ok(&reader, "read", json!({})).await;

    assert_eq!(first["forYou"], json!([]));
    assert_eq!(first["following"], json!({"billing": [sent]}));
    assert_eq!(second["following"], json!({}));
    assert_eq!(second["forYou"], json!([]));
    let later = ok(
        &writer_client,
        "send",
        json!({"short": "again", "tags": ["billing"]}),
    )
    .await;
    let third = ok(&reader, "read", json!({})).await;
    assert_eq!(
        ids_under(&third, "billing"),
        [later["id"].as_str().unwrap()]
    );
}

#[tokio::test]
async fn a_message_without_a_followed_tag_doesnt_arrive_and_your_own_never_does() {
    let board = Board::start(NO_LIMITS);
    let (_, reader) = follower(&board, &["billing"]).await;
    let (_, other) = follower(&board, &["billing"]).await;
    ok(
        &other,
        "send",
        json!({"short": "ci is red", "tags": ["ci"]}),
    )
    .await;
    ok(&other, "send", json!({"short": "no tags at all"})).await;
    ok(
        &reader,
        "send",
        json!({"short": "mine", "tags": ["billing"]}),
    )
    .await;

    let read = ok(&reader, "read", json!({})).await;

    assert_eq!(read["following"], json!({}));
    // The other member does get what the reader said.
    let theirs = ok(&other, "read", json!({})).await;
    assert_eq!(theirs["following"]["billing"][0]["short"], "mine");
}

#[tokio::test]
async fn a_message_with_two_followed_tags_arrives_once_under_the_first_alphabetically() {
    let board = Board::start(NO_LIMITS);
    let (_, reader) = follower(&board, &["urgent", "billing", "unrelated"]).await;
    let (_, writer) = follower(&board, &[]).await;
    let sent = ok(
        &writer,
        "send",
        json!({"short": "both", "tags": ["urgent", "billing"]}),
    )
    .await;

    let read = ok(&reader, "read", json!({})).await;

    assert_eq!(read["following"], json!({"billing": [sent]}));
}

#[tokio::test]
async fn following_lists_each_tags_messages_oldest_first_and_new_follows_start_at_the_cursor() {
    let board = Board::start(NO_LIMITS);
    let (_, reader) = follower(&board, &["a"]).await;
    let (_, writer) = follower(&board, &[]).await;
    let mut a = Vec::new();
    for n in 0..5 {
        let sent = ok(
            &writer,
            "send",
            json!({"short": format!("a{n}"), "tags": ["a"]}),
        )
        .await;
        a.push(sent["id"].as_str().unwrap().to_owned());
    }
    let b = ok(&writer, "send", json!({"short": "b", "tags": ["b"]})).await;

    let first = ok(&reader, "read", json!({})).await;
    ok(&reader, "profile", json!({"follows": ["a", "b"]})).await;
    let second = ok(&reader, "read", json!({})).await;

    assert_eq!(ids_under(&first, "a"), a);
    // `b` was sent before the reader followed it, and the first read had already moved on.
    assert_eq!(second["following"], json!({}));
    let c = ok(&writer, "send", json!({"short": "c", "tags": ["b"]})).await;
    let third = ok(&reader, "read", json!({})).await;
    assert_eq!(ids_under(&third, "b"), [c["id"].as_str().unwrap()]);
    assert_ne!(b["id"], c["id"]);
}

#[tokio::test]
async fn read_with_ids_returns_the_full_text_and_full_chars_only_when_there_is_one() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "Codex"]);
    let client = board.connect(&member.token).await;
    let text = "héllo wörld ✅ 日本語";
    let long = ok(
        &client,
        "send",
        json!({"short": "long", "full": text, "tags": ["x"]}),
    )
    .await;
    let short = ok(&client, "send", json!({"short": "short only"})).await;
    let (long_id, short_id) = (long["id"].as_str().unwrap(), short["id"].as_str().unwrap());

    let read = ok(
        &client,
        "read",
        json!({"ids": [short_id, long_id, short_id, "msg_0000000000"]}),
    )
    .await;

    let messages = read["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["id"], short_id);
    assert!(messages[0].get("full").is_none() && messages[0].get("fullChars").is_none());
    assert_eq!(messages[1]["id"], long_id);
    assert_eq!(messages[1]["full"], text);
    assert_eq!(messages[1]["fullChars"], text.chars().count());
    assert_eq!(messages[1]["tags"], json!(["x"]));
    assert_eq!(messages[1]["from"]["name"], "Codex");
    assert_eq!(read["notFound"], json!(["msg_0000000000"]));
    let all_found = ok(&client, "read", json!({"ids": [short_id]})).await;
    assert!(all_found.get("notFound").is_none(), "{all_found}");
}

#[tokio::test]
async fn a_public_message_has_no_recipients_wherever_it_is_read() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let sent = ok(
        &a_client,
        "send",
        json!({"short": format!("hello @{}", b.id)}),
    )
    .await;

    let by_id = ok(&b_client, "read", json!({"ids": [sent["id"]]})).await;
    assert_eq!(by_id["messages"][0]["to"], Value::Null);
    let missed = ok(&b_client, "read", json!({})).await;
    assert_eq!(missed["forYou"][0]["to"], Value::Null);
}

#[tokio::test]
async fn read_with_only_unknown_ids_is_not_visible_and_an_empty_or_huge_list_is_refused() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;

    let unknown = refused(&client, "read", json!({"ids": ["msg_0000000000", "nope"]})).await;
    let empty = refused(&client, "read", json!({"ids": []})).await;
    let many: Vec<String> = (0..51).map(|n| format!("msg_{n:010}")).collect();
    let huge = refused(&client, "read", json!({"ids": many})).await;

    assert_eq!(
        [&unknown, &empty, &huge].map(String::as_str),
        ["not_visible", "invalid", "too_large"]
    );
}

#[tokio::test]
async fn a_removed_authors_message_stays_readable_without_a_name() {
    let board = Board::start(NO_LIMITS);
    let author = board.add_member(&["--name", "Short lived"]);
    let reader = board.add_member(&[]);
    let author_client = board.connect(&author.token).await;
    let reader_client = board.connect(&reader.token).await;
    let sent = ok(
        &author_client,
        "send",
        json!({"short": "still here", "tags": ["x"]}),
    )
    .await;

    board.run(&["member", "remove", &author.id]);

    let read = ok(&reader_client, "read", json!({"ids": [sent["id"]]})).await;
    let message = &read["messages"][0];
    assert_eq!(message["short"], "still here");
    assert_eq!(message["from"], json!({"id": author.id, "name": null}));
}

#[tokio::test]
async fn a_read_writes_an_activity_line() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "Codex, schema"]);
    let client = board.connect(&member.token).await;
    let sent = ok(&client, "send", json!({"short": "hello"})).await;

    ok(&client, "read", json!({})).await;
    ok(&client, "read", json!({"ids": [sent["id"]]})).await;

    let line = board.wait_for_log(sent["id"].as_str().unwrap());
    assert!(line.contains("read"), "{line}");
    assert!(
        board
            .log()
            .iter()
            .filter(|line| line.contains("tool=\"read\""))
            .count()
            == 2,
        "{:?}",
        board.log()
    );
}

#[tokio::test]
async fn board_shows_the_most_recent_messages_newest_first_and_how_many_use_each_tag() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&["--name", "Claude Code"]);
    let client = board.connect(&member.token).await;
    let mut sent = Vec::new();
    for n in 0..22 {
        let tags = if n % 2 == 0 {
            json!(["even", "all"])
        } else {
            json!(["all"])
        };
        let message = ok(
            &client,
            "send",
            json!({"short": format!("m{n}"), "tags": tags}),
        )
        .await;
        sent.push(message);
    }

    let shown = ok(&client, "board", json!({})).await;

    assert_eq!(shown["tags"], json!({"all": 22, "even": 11}));
    let recent = shown["recent"].as_array().unwrap();
    assert_eq!(recent.len(), 20);
    let expected: Vec<_> = sent.iter().skip(2).rev().cloned().collect();
    assert_eq!(recent, &expected);
    assert_eq!(recent[0]["short"], "m21");
    assert_eq!(
        recent[0]["from"],
        json!({"id": member.id, "name": "Claude Code"})
    );
}

#[tokio::test]
async fn a_board_with_no_messages_has_no_tags_and_nothing_recent() {
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;

    let shown = ok(&client, "board", json!({})).await;

    assert_eq!(shown["tags"], json!({}));
    assert_eq!(shown["recent"], json!([]));
}

#[tokio::test]
async fn refused_sends_store_nothing() {
    let board = Board::start("[limits]\nshort_chars = 5\ntags_per_message = 1\n");
    let member = board.add_member(&[]);
    let client = board.connect(&member.token).await;

    refused(&client, "send", json!({"short": "too long for five"})).await;
    refused(&client, "send", json!({"short": "ok", "tags": ["Bad"]})).await;
    refused(&client, "send", json!({"short": "ok", "tags": ["a", "b"]})).await;
    refused(
        &client,
        "send",
        json!({"short": "ok", "tags": ["fine"], "full": " "}),
    )
    .await;

    let shown = ok(&client, "board", json!({})).await;
    assert_eq!(shown["recent"], json!([]));
    assert_eq!(shown["tags"], json!({}));
}

#[tokio::test]
async fn messages_sent_in_quick_succession_keep_their_order() {
    // Sent back to back, several land in the same millisecond, so their send times tie.
    let board = Board::start(NO_LIMITS);
    let member = board.add_member(&[]);
    let (_, reader) = follower(&board, &["t"]).await;
    let client = board.connect(&member.token).await;
    let mut sent = Vec::new();
    for n in 0..30 {
        let message = ok(
            &client,
            "send",
            json!({"short": format!("m{n}"), "tags": ["t"]}),
        )
        .await;
        sent.push(message["id"].as_str().unwrap().to_owned());
    }

    let read = ok(&reader, "read", json!({})).await;
    let shown = ok(&client, "board", json!({})).await;

    assert_eq!(ids_under(&read, "t"), sent);
    let newest: Vec<_> = shown["recent"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].clone())
        .collect();
    let expected: Vec<_> = sent.iter().rev().take(20).map(|id| json!(id)).collect();
    assert_eq!(newest, expected);
}

#[tokio::test]
async fn read_returns_at_most_100_followed_messages_then_the_rest_with_none_lost_or_repeated() {
    let board = Board::start("[rate_limit]\nper_member_burst = 500\n");
    let (_, reader) = follower(&board, &["t"]).await;
    let (_, writer) = follower(&board, &[]).await;
    let mut sent = Vec::new();
    for n in 0..105 {
        let message = ok(
            &writer,
            "send",
            json!({"short": format!("m{n}"), "tags": ["t"]}),
        )
        .await;
        sent.push(message["id"].as_str().unwrap().to_owned());
    }

    let first = ok(&reader, "read", json!({})).await;
    let second = ok(&reader, "read", json!({})).await;
    let third = ok(&reader, "read", json!({})).await;

    assert_eq!(ids_under(&first, "t"), sent[..100]);
    assert_eq!(first["more"], true);
    assert_eq!(ids_under(&second, "t"), sent[100..]);
    assert!(second.get("more").is_none(), "{second}");
    assert_eq!(third["following"], json!({}));
}

/// The ids in a `read`'s `forYou`, oldest first.
fn for_you_ids(read: &Value) -> Vec<String> {
    read["forYou"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_owned())
        .collect()
}

fn id_of(message: &Value) -> String {
    message["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_private_message_is_invisible_to_a_non_member_in_read_board_and_read_by_id() {
    let board = Board::start(NO_LIMITS);
    let (a, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &["x"]).await;
    let (_, c_client) = follower(&board, &["x"]).await;
    let secret = ok(
        &a_client,
        "send",
        json!({"short": "secret", "full": "details", "tags": ["x"], "to": [b.id]}),
    )
    .await;
    let open = ok(&a_client, "send", json!({"short": "open", "tags": ["x"]})).await;
    let secret_id = id_of(&secret);

    // The outsider follows the tag and still sees only the public message.
    let read = ok(&c_client, "read", json!({})).await;
    assert_eq!(read["forYou"], json!([]));
    assert_eq!(read["following"], json!({"x": [open]}));
    let shown = ok(&c_client, "board", json!({})).await;
    assert_eq!(shown["recent"], json!([open]));
    assert_eq!(shown["tags"], json!({"x": 1}));
    assert_eq!(
        refused(&c_client, "read", json!({"ids": [secret_id]})).await,
        "not_visible"
    );
    let mixed = ok(&c_client, "read", json!({"ids": [secret_id, open["id"]]})).await;
    assert_eq!(mixed["messages"].as_array().unwrap().len(), 1);
    assert_eq!(mixed["notFound"], json!([secret_id]));
    assert_eq!(
        refused(&c_client, "acknowledge", json!({"ids": [secret_id]})).await,
        "not_visible"
    );

    // Its group sees it: as for them, never under the tag, and in the tag counts.
    let read = ok(&b_client, "read", json!({})).await;
    assert_eq!(for_you_ids(&read), [secret_id.as_str()]);
    assert_eq!(read["following"], json!({"x": [open]}));
    assert_eq!(read["forYou"][0]["to"], json!([b.id]));
    for client in [&a_client, &b_client] {
        let shown = ok(client, "board", json!({})).await;
        assert_eq!(shown["tags"], json!({"x": 2}));
        assert_eq!(shown["recent"], json!([open]));
        let full = ok(client, "read", json!({"ids": [secret_id]})).await;
        assert_eq!(full["messages"][0]["full"], "details");
        assert_eq!(full["messages"][0]["from"]["id"], a.id.as_str());
    }
}

#[tokio::test]
async fn a_reply_to_a_private_message_is_private_to_the_same_group() {
    let board = Board::start(NO_LIMITS);
    let (a, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let (_, c_client) = follower(&board, &[]).await;
    let root = ok(&a_client, "send", json!({"short": "root", "to": [b.id]})).await;

    let answer = ok(
        &b_client,
        "send",
        json!({"short": "answer", "reply_to": root["id"], "tags": ["t"]}),
    )
    .await;
    let deeper = ok(
        &a_client,
        "send",
        json!({"short": "deeper", "reply_to": answer["id"]}),
    )
    .await;

    assert_eq!(answer["replyTo"], root["id"]);
    assert_eq!(answer["thread"], root["id"]);
    assert_eq!(deeper["thread"], root["id"]);
    assert_eq!(answer["to"], json!([a.id]));
    assert_eq!(deeper["to"], json!([b.id]));
    for message in [&answer, &deeper] {
        assert_eq!(
            refused(&c_client, "read", json!({"ids": [message["id"]]})).await,
            "not_visible"
        );
        let found = ok(&a_client, "read", json!({"ids": [message["id"]]})).await;
        assert_eq!(found["messages"][0]["short"], message["short"]);
    }
    let outsider = ok(&c_client, "read", json!({})).await;
    assert_eq!(outsider["forYou"], json!([]));
    assert_eq!(ok(&c_client, "board", json!({})).await["tags"], json!({}));
    // The outsider can't reply to it, and finds out nothing more than that it can't see it.
    for target in [root["id"].clone(), json!("msg_0000000000")] {
        let code = refused(
            &c_client,
            "send",
            json!({"short": "me too", "reply_to": target}),
        )
        .await;
        assert_eq!(code, "not_visible");
    }
}

#[tokio::test]
async fn a_reply_to_a_public_message_is_public_and_a_reply_cant_set_to() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let root = ok(&a_client, "send", json!({"short": "root", "tags": ["t"]})).await;

    let answer = ok(
        &b_client,
        "send",
        json!({"short": "answer", "reply_to": root["id"]}),
    )
    .await;
    let widened = refused(
        &b_client,
        "send",
        json!({"short": "narrowed", "reply_to": root["id"], "to": [b.id]}),
    )
    .await;
    let empty_to = refused(&b_client, "send", json!({"short": "s", "to": []})).await;

    assert_eq!(answer["to"], Value::Null);
    assert_eq!(answer["thread"], root["id"]);
    assert_eq!(widened, "invalid");
    assert_eq!(empty_to, "invalid");
    let shown = ok(&b_client, "board", json!({})).await;
    assert_eq!(shown["recent"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn a_mention_of_a_non_member_in_a_private_message_is_refused_and_stores_nothing() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let (c, _) = follower(&board, &[]).await;

    let in_short = refused(
        &a_client,
        "send",
        json!({"short": format!("hello @{}", c.id), "to": [b.id]}),
    )
    .await;
    let in_full = refused(
        &a_client,
        "send",
        json!({"short": "hello", "full": format!("and @{}", c.id), "to": [b.id]}),
    )
    .await;
    let inside = ok(
        &a_client,
        "send",
        json!({"short": format!("hello @{}", b.id), "to": [b.id]}),
    )
    .await;

    assert_eq!(in_short, "mention_outside_group");
    assert_eq!(in_full, "mention_outside_group");
    assert!(inside.get("unknownMentions").is_none(), "{inside}");
    let read = ok(&b_client, "read", json!({})).await;
    assert_eq!(for_you_ids(&read), [id_of(&inside)]);
}

#[tokio::test]
async fn an_unknown_mention_is_reported_back_and_a_known_one_makes_the_message_for_them() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let (_, c_client) = follower(&board, &[]).await;

    let sent = ok(
        &a_client,
        "send",
        json!({"short": format!("ping @{} and @m_zzzzzz", b.id), "tags": ["t"]}),
    )
    .await;

    assert_eq!(sent["unknownMentions"], json!(["m_zzzzzz"]));
    let read = ok(&b_client, "read", json!({})).await;
    assert_eq!(for_you_ids(&read), [id_of(&sent)]);
    assert_eq!(ok(&c_client, "read", json!({})).await["forYou"], json!([]));
    let full = ok(&b_client, "read", json!({"ids": [sent["id"]]})).await;
    assert_eq!(full["messages"][0]["mentions"][0]["id"], b.id.as_str());
    assert!(full["messages"][0].get("unknownMentions").is_none());
}

#[tokio::test]
async fn an_unknown_recipient_a_crowd_and_yourself_are_refused() {
    let board = Board::start("[limits]\nrecipients = 2\n");
    let (a, a_client) = follower(&board, &[]).await;
    let (b, _) = follower(&board, &[]).await;
    let (c, _) = follower(&board, &[]).await;
    let (d, _) = follower(&board, &[]).await;

    let unknown = refused(
        &a_client,
        "send",
        json!({"short": "s", "to": [b.id, "m_zzzzzz"]}),
    )
    .await;
    let crowd = refused(
        &a_client,
        "send",
        json!({"short": "s", "to": [b.id, c.id, d.id]}),
    )
    .await;
    let myself = refused(&a_client, "send", json!({"short": "s", "to": [a.id]})).await;
    let fine = ok(
        &a_client,
        "send",
        json!({"short": "s", "to": [c.id, b.id, c.id]}),
    )
    .await;

    assert_eq!(unknown, "unknown_member");
    assert_eq!(crowd, "too_large");
    assert_eq!(myself, "invalid");
    let mut both = vec![b.id.clone(), c.id.clone()];
    both.sort();
    assert_eq!(fine["to"], json!(both));
}

#[tokio::test]
async fn pending_messages_for_you_stay_in_every_read_until_acknowledged() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let one = ok(&a_client, "send", json!({"short": "one", "to": [b.id]})).await;
    let two = ok(
        &a_client,
        "send",
        json!({"short": format!("two @{}", b.id)}),
    )
    .await;
    let both = [id_of(&one), id_of(&two)];

    let first = ok(&b_client, "read", json!({})).await;
    let second = ok(&b_client, "read", json!({})).await;
    let acknowledged = ok(
        &b_client,
        "acknowledge",
        json!({"ids": [one["id"]], "emoji": "👀"}),
    )
    .await;
    let third = ok(&b_client, "read", json!({})).await;
    let again = ok(
        &b_client,
        "acknowledge",
        json!({"ids": [one["id"]], "emoji": "✅"}),
    )
    .await;
    let bare = ok(&b_client, "acknowledge", json!({"ids": [two["id"]]})).await;
    let fourth = ok(&b_client, "read", json!({})).await;

    assert_eq!(for_you_ids(&first), both);
    assert_eq!(for_you_ids(&second), both);
    assert_eq!(
        acknowledged,
        json!({"acknowledged": [one["id"]], "emoji": "👀"})
    );
    assert_eq!(for_you_ids(&third), [id_of(&two)]);
    assert_eq!(again["emoji"], "✅");
    assert_eq!(bare["emoji"], Value::Null);
    assert_eq!(fourth["forYou"], json!([]));
}

#[tokio::test]
async fn an_acknowledgement_is_one_emoji_never_text_and_a_refused_one_changes_nothing() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let sent = ok(&a_client, "send", json!({"short": "hi", "to": [b.id]})).await;
    let public = ok(&a_client, "send", json!({"short": "public"})).await;

    for bad in ["👀👀", "ok", "👀 ok", "", "a", "👍🏽👍🏽"] {
        let code = refused(
            &b_client,
            "acknowledge",
            json!({"ids": [sent["id"]], "emoji": bad}),
        )
        .await;
        assert_eq!(code, "invalid", "{bad:?}");
    }
    let not_for_you = refused(&b_client, "acknowledge", json!({"ids": [public["id"]]})).await;
    let unknown = refused(&b_client, "acknowledge", json!({"ids": ["msg_0000000000"]})).await;
    let half = refused(
        &b_client,
        "acknowledge",
        json!({"ids": [sent["id"], public["id"]]}),
    )
    .await;
    let empty = refused(&b_client, "acknowledge", json!({"ids": []})).await;
    for good in ["🙅", "👍🏽", "🇸🇪", "1️⃣"] {
        ok(
            &b_client,
            "acknowledge",
            json!({"ids": [sent["id"]], "emoji": good}),
        )
        .await;
    }

    assert_eq!(
        [&not_for_you, &unknown, &half, &empty].map(String::as_str),
        ["invalid", "not_visible", "invalid", "invalid"]
    );
    // Nothing above had changed it until the good emoji.
    let read = ok(&b_client, "read", json!({})).await;
    assert_eq!(read["forYou"], json!([]));
}

#[tokio::test]
async fn a_refused_acknowledgement_leaves_the_message_pending() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let sent = ok(&a_client, "send", json!({"short": "hi", "to": [b.id]})).await;

    refused(
        &b_client,
        "acknowledge",
        json!({"ids": [sent["id"]], "emoji": "ok"}),
    )
    .await;

    let read = ok(&b_client, "read", json!({})).await;
    assert_eq!(for_you_ids(&read), [id_of(&sent)]);
}

#[tokio::test]
async fn a_reply_acknowledges_what_it_answers_and_the_answer_is_for_the_asker() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let asked = ok(
        &a_client,
        "send",
        json!({"short": "can you?", "to": [b.id]}),
    )
    .await;
    let other = ok(&a_client, "send", json!({"short": "also", "to": [b.id]})).await;
    assert_eq!(
        for_you_ids(&ok(&b_client, "read", json!({})).await).len(),
        2
    );

    let answer = ok(
        &b_client,
        "send",
        json!({"short": "yes", "reply_to": asked["id"]}),
    )
    .await;

    let b_read = ok(&b_client, "read", json!({})).await;
    assert_eq!(for_you_ids(&b_read), [id_of(&other)]);
    let a_read = ok(&a_client, "read", json!({})).await;
    assert_eq!(for_you_ids(&a_read), [id_of(&answer)]);
}

#[tokio::test]
async fn a_message_that_mentions_you_and_has_a_followed_tag_is_only_in_for_you() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &["t"]).await;
    let both = ok(
        &a_client,
        "send",
        json!({"short": format!("@{} look", b.id), "tags": ["t"]}),
    )
    .await;
    let plain = ok(&a_client, "send", json!({"short": "plain", "tags": ["t"]})).await;

    let read = ok(&b_client, "read", json!({})).await;
    acknowledged_and_read_again(&b_client, &both).await;

    assert_eq!(for_you_ids(&read), [id_of(&both)]);
    assert_eq!(read["following"], json!({"t": [plain]}));
}

/// Acknowledges `message` and reads again: it comes back in neither list.
async fn acknowledged_and_read_again(client: &Client, message: &Value) {
    ok(client, "acknowledge", json!({"ids": [message["id"]]})).await;
    let again = ok(client, "read", json!({})).await;
    assert_eq!(again["forYou"], json!([]));
    assert_eq!(again["following"], json!({}));
}

#[tokio::test]
async fn the_inbox_carries_a_new_message_once_and_counts_what_is_pending() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let first = ok_with_inbox(&b_client, "board", json!({})).await;
    assert_eq!(
        first["inbox"],
        json!({"new": [], "pending": 0, "following": {}})
    );
    let sent = ok(&a_client, "send", json!({"short": "for you", "to": [b.id]})).await;

    let second = ok_with_inbox(&b_client, "status", json!({"entries": []})).await;
    let third = ok_with_inbox(&b_client, "board", json!({})).await;

    assert_eq!(
        second["inbox"],
        json!({
            "new": [{"id": sent["id"], "from": sent["from"], "short": "for you"}],
            "pending": 1,
            "following": {}
        })
    );
    assert_eq!(
        third["inbox"],
        json!({"new": [], "pending": 1, "following": {}})
    );
    // Still pending in `read`, and acknowledging brings the count down.
    let read = ok_with_inbox(&b_client, "read", json!({})).await;
    assert_eq!(for_you_ids(&read), [id_of(&sent)]);
    let acknowledged = ok_with_inbox(&b_client, "acknowledge", json!({"ids": [sent["id"]]})).await;
    assert_eq!(acknowledged["inbox"]["pending"], 0);
}

#[tokio::test]
async fn a_message_read_before_the_inbox_is_not_carried_by_it_too() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let sent = ok(&a_client, "send", json!({"short": "hi", "to": [b.id]})).await;

    let read = ok_with_inbox(&b_client, "read", json!({})).await;
    let next = ok_with_inbox(&b_client, "board", json!({})).await;

    assert_eq!(for_you_ids(&read), [id_of(&sent)]);
    assert_eq!(read["inbox"]["new"], json!([]));
    assert_eq!(read["inbox"]["pending"], 1);
    assert_eq!(next["inbox"]["new"], json!([]));
}

#[tokio::test]
async fn the_inbox_counts_new_followed_messages_per_tag_until_the_next_read() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (_, b_client) = follower(&board, &["t", "u"]).await;
    ok(&a_client, "send", json!({"short": "1", "tags": ["t", "u"]})).await;
    ok(&a_client, "send", json!({"short": "2", "tags": ["u"]})).await;
    ok(&a_client, "send", json!({"short": "3", "tags": ["other"]})).await;

    let before = ok_with_inbox(&b_client, "board", json!({})).await;
    ok(&b_client, "read", json!({})).await;
    let after = ok_with_inbox(&b_client, "board", json!({})).await;

    assert_eq!(before["inbox"]["following"], json!({"t": 1, "u": 2}));
    assert_eq!(after["inbox"]["following"], json!({}));
}

#[tokio::test]
async fn every_tool_result_carries_an_inbox_and_a_refusal_carries_none() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let sent = ok(&a_client, "send", json!({"short": "hi", "to": [b.id]})).await;

    for (tool, arguments) in [
        ("board", json!({})),
        ("status", json!({"entries": ["x"]})),
        ("profile", json!({})),
        ("send", json!({"short": "s"})),
        ("read", json!({"ids": [sent["id"]]})),
        ("read", json!({})),
        ("acknowledge", json!({"ids": [sent["id"]]})),
    ] {
        ok_with_inbox(&b_client, tool, arguments).await;
    }
    let result = call(&b_client, "acknowledge", json!({"ids": ["msg_0000000000"]})).await;
    assert_eq!(result.is_error, Some(true));
    assert!(result.structured_content.unwrap().get("inbox").is_none());
}

#[tokio::test]
async fn a_private_messages_text_never_reaches_the_activity_log() {
    let board = Board::start(NO_LIMITS);
    let (a, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let secret = ok(
        &a_client,
        "send",
        json!({"short": "TOPSECRET direct", "tags": ["x"], "to": [b.id]}),
    )
    .await;
    ok(
        &b_client,
        "send",
        json!({"short": "TOPSECRET reply", "reply_to": secret["id"]}),
    )
    .await;
    ok(&a_client, "send", json!({"short": "plain public text"})).await;

    let line = board.wait_for_log(&format!("→ 1: {}", b.id));
    board.wait_for_log("plain public text");
    assert!(line.contains(&a.id), "{line}");
    assert!(line.contains("#x"), "{line}");
    let reply = board.wait_for_log(&format!("↩ {}", secret["id"].as_str().unwrap()));
    assert!(!reply.contains("TOPSECRET"), "{reply}");
    for line in board.log() {
        assert!(
            !line.contains("TOPSECRET"),
            "private text was logged: {line}"
        );
    }
}

/// The receipts the author sees on its own message `id`, as `[member id, state, emoji]` triples.
async fn receipts_of(client: &Client, id: &Value) -> Vec<(String, String, Option<String>)> {
    let read = ok(client, "read", json!({"ids": [id]})).await;
    read["messages"][0]["receipts"]
        .as_array()
        .unwrap_or_else(|| panic!("no receipts in {read}"))
        .iter()
        .map(|r| {
            (
                r["member"]["id"].as_str().unwrap().to_owned(),
                r["state"].as_str().unwrap().to_owned(),
                r.get("emoji").map(|e| e.as_str().unwrap().to_owned()),
            )
        })
        .collect()
}

fn receipt(member: &Issued, state: &str, emoji: Option<&str>) -> (String, String, Option<String>) {
    (
        member.id.clone(),
        state.to_owned(),
        emoji.map(str::to_owned),
    )
}

#[tokio::test]
async fn each_receipt_state_is_reached_by_its_own_action() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let by_emoji = ok(&a_client, "send", json!({"short": "one", "to": [b.id]})).await;
    let bare = ok(&a_client, "send", json!({"short": "two", "to": [b.id]})).await;
    let replied = ok(&a_client, "send", json!({"short": "three", "to": [b.id]})).await;

    let delivered = receipts_of(&a_client, &by_emoji["id"]).await;
    // The author reading its own messages doesn't make them seen by anyone else.
    ok(&b_client, "read", json!({})).await;
    let seen = receipts_of(&a_client, &by_emoji["id"]).await;
    ok(
        &b_client,
        "acknowledge",
        json!({"ids": [by_emoji["id"]], "emoji": "👀"}),
    )
    .await;
    ok(&b_client, "acknowledge", json!({"ids": [bare["id"]]})).await;
    ok(
        &b_client,
        "send",
        json!({"short": "answer", "reply_to": replied["id"]}),
    )
    .await;

    assert_eq!(delivered, [receipt(&b, "delivered", None)]);
    assert_eq!(seen, [receipt(&b, "seen", None)]);
    assert_eq!(
        receipts_of(&a_client, &by_emoji["id"]).await,
        [receipt(&b, "acknowledged", Some("👀"))]
    );
    assert_eq!(
        receipts_of(&a_client, &bare["id"]).await,
        [receipt(&b, "acknowledged", None)]
    );
    assert_eq!(
        receipts_of(&a_client, &replied["id"]).await,
        [receipt(&b, "replied", None)]
    );
}

#[tokio::test]
async fn a_receipt_carries_the_member_and_when_the_message_reached_its_state() {
    let board = Board::start(NO_LIMITS);
    let a = board.add_member(&["--name", "Author"]);
    let a_client = board.connect(&a.token).await;
    let b = board.add_member(&["--name", "Recipient"]);
    let b_client = board.connect(&b.token).await;
    let sent = ok(&a_client, "send", json!({"short": "hi", "to": [b.id]})).await;
    ok(&b_client, "read", json!({})).await;

    let read = ok(&a_client, "read", json!({"ids": [sent["id"]]})).await;

    let receipt = &read["messages"][0]["receipts"][0];
    assert_eq!(receipt["member"]["id"], b.id.as_str());
    assert_eq!(receipt["member"]["name"], "Recipient");
    assert_eq!(receipt["state"], "seen");
    assert!(receipt.get("emoji").is_none());
    assert!(receipt["at"].as_str().unwrap().ends_with('Z'), "{receipt}");
}

#[tokio::test]
async fn only_the_author_sees_receipts_not_the_recipient_nor_a_third_member() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let (_, c_client) = follower(&board, &["x"]).await;
    let public = ok(
        &a_client,
        "send",
        json!({"short": "open", "tags": ["x"], "full": "text"}),
    )
    .await;
    let mention = ok(
        &a_client,
        "send",
        json!({"short": format!("look @{}", b.id), "tags": ["x"]}),
    )
    .await;
    let private = ok(&a_client, "send", json!({"short": "dm", "to": [b.id]})).await;
    ok(&b_client, "acknowledge", json!({"ids": [mention["id"]]})).await;
    let ids = json!([public["id"], mention["id"], private["id"]]);

    let own = ok(&a_client, "read", json!({"ids": ids})).await;
    let theirs = ok(&b_client, "read", json!({"ids": ids})).await;
    let outsider = ok(&c_client, "read", json!({"ids": ids})).await;
    let missed = ok(&c_client, "read", json!({})).await;
    let board_view = ok(&c_client, "board", json!({})).await;

    assert!(
        own["messages"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["receipts"].is_array())
    );
    // A public message nobody follows into is for nobody, so it has no receipts to show.
    assert_eq!(own["messages"][0]["receipts"], json!([]));
    assert_eq!(own["messages"][1]["receipts"][0]["state"], "acknowledged");
    assert_eq!(own["messages"][2]["receipts"][0]["state"], "seen");
    for read in [&theirs, &outsider] {
        for message in read["messages"].as_array().unwrap() {
            assert!(message.get("receipts").is_none(), "{message}");
        }
    }
    assert_eq!(outsider["messages"].as_array().unwrap().len(), 2);
    for text in [missed.to_string(), board_view.to_string()] {
        assert!(!text.contains("receipts"), "{text}");
    }
}

#[tokio::test]
async fn receipts_on_a_private_group_message_list_every_other_member_with_their_own_state() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let (c, c_client) = follower(&board, &[]).await;
    let (d, _) = follower(&board, &[]).await;
    let sent = ok(
        &a_client,
        "send",
        json!({"short": "group", "to": [b.id, c.id, d.id]}),
    )
    .await;
    ok(&b_client, "read", json!({})).await;
    ok(
        &c_client,
        "acknowledge",
        json!({"ids": [sent["id"]], "emoji": "✅"}),
    )
    .await;

    let mut receipts = receipts_of(&a_client, &sent["id"]).await;
    receipts.sort();
    let mut expected = vec![
        receipt(&b, "seen", None),
        receipt(&c, "acknowledged", Some("✅")),
        receipt(&d, "delivered", None),
    ];
    expected.sort();

    assert_eq!(receipts, expected);
}

#[tokio::test]
async fn following_a_tag_makes_no_receipt_for_a_public_message() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (_, b_client) = follower(&board, &["x"]).await;
    let sent = ok(&a_client, "send", json!({"short": "open", "tags": ["x"]})).await;
    let read = ok(&b_client, "read", json!({})).await;

    assert_eq!(for_you_ids(&read), Vec::<String>::new());
    assert_eq!(read["following"]["x"][0]["id"], sent["id"]);
    assert_eq!(receipts_of(&a_client, &sent["id"]).await, []);
}

#[tokio::test]
async fn search_returns_compact_visible_messages_newest_first_with_an_inbox() {
    let board = Board::start(NO_LIMITS);
    let (_, a_client) = follower(&board, &[]).await;
    let (_, b_client) = follower(&board, &[]).await;
    let first = ok(
        &a_client,
        "send",
        json!({"short": "billing fixed", "full": "rounding in invoices", "tags": ["billing"]}),
    )
    .await;
    ok(&a_client, "send", json!({"short": "unrelated"})).await;
    let second = ok(&a_client, "send", json!({"short": "more billing"})).await;

    let found = ok_with_inbox(&b_client, "search", json!({"query": "billing"})).await;
    assert_eq!(found["messages"], json!([second, first]));
    assert!(found["messages"][1]["fullChars"].is_number());
    assert!(found["messages"][0].get("full").is_none());
    assert_eq!(found["inbox"]["pending"], 0);
    // Words in `full` are found too, though the compact form doesn't carry them.
    let found = ok(&b_client, "search", json!({"query": "invoice"})).await;
    assert_eq!(found["messages"], json!([first]));
    let found = ok(&b_client, "search", json!({"query": "nothing like it"})).await;
    assert_eq!(found["messages"], json!([]));
}

#[tokio::test]
async fn search_never_shows_a_private_message_to_an_outsider_but_does_to_its_group() {
    let board = Board::start(NO_LIMITS);
    let (a, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let (_, c_client) = follower(&board, &[]).await;
    let secret = ok(
        &a_client,
        "send",
        json!({"short": "the vault code is swordfish", "to": [b.id]}),
    )
    .await;
    let answer = ok(
        &b_client,
        "send",
        json!({"short": "swordfish received", "reply_to": secret["id"]}),
    )
    .await;
    let open = ok(&a_client, "send", json!({"short": "swordfish is public"})).await;

    let outsider = ok(&c_client, "search", json!({"query": "swordfish"})).await;
    assert_eq!(outsider["messages"], json!([open]));
    for client in [&a_client, &b_client] {
        let found = ok(client, "search", json!({"query": "swordfish"})).await;
        let mut ids: Vec<_> = found["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(id_of)
            .collect();
        // All three match; which comes first is for relevance to say.
        ids.sort();
        let mut expected = [id_of(&open), id_of(&answer), id_of(&secret)];
        expected.sort();
        assert_eq!(ids, expected);
    }
    let by_author = ok(
        &c_client,
        "search",
        json!({"query": "swordfish", "from": a.id}),
    )
    .await;
    assert_eq!(by_author["messages"], json!([open]));
}

#[tokio::test]
async fn search_filters_by_tags_author_and_instant_and_honours_the_limit() {
    let board = Board::start(NO_LIMITS);
    let (a, a_client) = follower(&board, &[]).await;
    let (b, b_client) = follower(&board, &[]).await;
    let both = ok(
        &a_client,
        "send",
        json!({"short": "note", "tags": ["x", "y"]}),
    )
    .await;
    let only_x = ok(&b_client, "send", json!({"short": "note", "tags": ["x"]})).await;
    let plain = ok(&b_client, "send", json!({"short": "note"})).await;

    let search =
        async |arguments: Value| ok(&a_client, "search", arguments).await["messages"].clone();
    assert_eq!(
        search(json!({"query": "note"})).await,
        json!([plain, only_x, both])
    );
    assert_eq!(
        search(json!({"query": "note", "tags": ["x"]})).await,
        json!([only_x, both])
    );
    assert_eq!(
        search(json!({"query": "note", "tags": ["x", "y"]})).await,
        json!([both])
    );
    assert_eq!(
        search(json!({"query": "note", "from": b.id})).await,
        json!([plain, only_x])
    );
    assert_eq!(
        search(json!({"query": "note", "from": a.id})).await,
        json!([both])
    );
    assert_eq!(
        search(json!({"query": "note", "limit": 2})).await,
        json!([plain, only_x])
    );
    let sent_at = both["sentAt"].as_str().unwrap();
    assert_eq!(
        search(json!({"query": "note", "since": sent_at}))
            .await
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        search(json!({"query": "note", "since": "2999-01-01T00:00:00Z"})).await,
        json!([])
    );
}

#[tokio::test]
async fn search_refuses_what_makes_no_sense_with_the_right_code() {
    let board = Board::start(NO_LIMITS);
    let (_, client) = follower(&board, &[]).await;
    let long = "a".repeat(201);
    let cases = [
        (json!({"query": ""}), "invalid"),
        (json!({"query": "  -  "}), "invalid"),
        (json!({"query": long}), "too_large"),
        (json!({"query": "x", "limit": 0}), "invalid"),
        (json!({"query": "x", "since": "last week"}), "invalid"),
        (json!({"query": "x", "from": "nobody"}), "invalid"),
        (json!({"query": "x", "tags": ["Not Valid"]}), "invalid"),
    ];
    for (arguments, code) in cases {
        assert_eq!(
            refused(&client, "search", arguments.clone()).await,
            code,
            "{arguments}"
        );
    }
    // The most is kept, not refused.
    ok(&client, "search", json!({"query": "x", "limit": 5000})).await;
}

#[tokio::test]
async fn search_takes_fts_syntax_as_plain_words_and_never_fails_on_it() {
    let board = Board::start(NO_LIMITS);
    let (_, client) = follower(&board, &[]).await;
    let sent = ok(
        &client,
        "send",
        json!({"short": "say \"hello\" NEAR the star* -dash c:d"}),
    )
    .await;

    // Each of these has a word in it that the message has, and so finds it.
    for query in [
        "\"hello\"",
        "\"hello",
        "star*",
        "NEAR",
        "-dash",
        "c:d",
        "(hello)",
        "hello NEAR",
        "^say",
    ] {
        let found = ok(&client, "search", json!({"query": query})).await;
        assert_eq!(found["messages"], json!([sent]), "{query:?}");
    }
    // These have words the message doesn't: a search that finds nothing, not an error.
    for query in [
        "hello OR",
        "hello AND",
        "NEAR/2 star",
        "a:b",
        "NEAR(x y)",
        "'; drop table message; --",
    ] {
        let found = ok(&client, "search", json!({"query": query})).await;
        assert_eq!(found["messages"], json!([]), "{query:?}");
    }
    // And these have no word at all.
    for query in ["\"", "*", "()", "-", "\"\" \"\""] {
        assert_eq!(
            refused(&client, "search", json!({"query": query})).await,
            "invalid",
            "{query:?}"
        );
    }
}

#[tokio::test]
async fn a_search_writes_an_activity_line_with_its_query_and_filters() {
    let board = Board::start(NO_LIMITS);
    let (a, client) = follower(&board, &[]).await;
    ok(
        &client,
        "search",
        json!({"query": "billing\nforged line", "tags": ["x"], "limit": 3}),
    )
    .await;

    let line = board.wait_for_log("search");
    assert!(line.contains(&a.id), "{line}");
    assert!(line.contains("billing"), "{line}");
    assert!(line.contains("#x") && line.contains("limit:3"), "{line}");
    assert!(!line.contains('\n'));
}

#[tokio::test]
async fn serve_removes_what_aged_out_but_not_what_is_pending_and_forever_removes_nothing() {
    let mut board = Board::start(NO_LIMITS);
    let a = board.add_member(&[]);
    let b = board.add_member(&[]);
    let a_client = board.connect(&a.token).await;
    let b_client = board.connect(&b.token).await;
    let open = ok(&a_client, "send", json!({"short": "zebra census"})).await;
    let handled = ok(
        &a_client,
        "send",
        json!({"short": "zebra handled", "to": [b.id]}),
    )
    .await;
    ok(&b_client, "acknowledge", json!({"ids": [handled["id"]]})).await;
    let pending = ok(
        &a_client,
        "send",
        json!({"short": "zebra waiting", "to": [b.id]}),
    )
    .await;
    // The retention is in seconds, so the messages age out while the server is stopped.
    std::thread::sleep(Duration::from_millis(1500));

    board.restart("retention = \"forever\"");
    let b_client = board.connect(&b.token).await;
    let found = ok(&b_client, "search", json!({"query": "zebra"})).await;
    assert_eq!(found["messages"].as_array().unwrap().len(), 3);
    assert!(
        board.log().iter().all(|line| !line.contains("retention")),
        "{:?}",
        board.log()
    );

    board.restart("retention = \"1s\"");
    let line = board.wait_for_log("retention removed 2 messages");
    assert!(line.contains("0 private groups"), "{line}");
    let b_client = board.connect(&b.token).await;
    let found = ok(&b_client, "search", json!({"query": "zebra"})).await;
    assert_eq!(found["messages"], json!([pending]));
    let missed = ok(&b_client, "read", json!({})).await;
    assert_eq!(for_you_ids(&missed), [id_of(&pending)]);
    assert_eq!(
        refused(&b_client, "read", json!({"ids": [open["id"]]})).await,
        "not_visible"
    );
}
