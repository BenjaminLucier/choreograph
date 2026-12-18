//! The operator console, through the binary: its embedded files served with the right caching
//! and policy on loopback only, and a live stream that sees every message, private ones included,
//! and never a token.

#![cfg_attr(
    not(feature = "web"),
    expect(
        dead_code,
        reason = "most of this file tests the console, which is compiled out"
    )
)]

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{RoleClient, ServiceExt};
use serde_json::Value;
#[cfg(feature = "web")]
use serde_json::json;
use tempfile::TempDir;

mod common;

use common::choreography;

type Client = RunningService<RoleClient, ()>;

struct Issued {
    id: String,
    token: String,
}

/// A running `choreography serve` with its own database. Killed when dropped.
struct Board {
    dir: TempDir,
    child: Child,
    port: u16,
    log: Arc<Mutex<Vec<String>>>,
}

impl Board {
    /// Starts a server bound to `addr`, whose port is 0.
    fn start(addr: &str) -> Self {
        Self::start_with(addr, &[])
    }

    /// As [`Board::start`], with these settings in the environment.
    fn start_with(addr: &str, settings: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut child = choreography(dir.path())
            .envs(settings.iter().copied())
            .args(["serve", "--addr", addr])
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
        let mut board = Self {
            dir,
            child,
            port: 0,
            log,
        };
        let line = board.wait_for_log("listening");
        let (_, rest) = line.split_once("addr=").unwrap();
        let bound = rest.split_whitespace().next().unwrap();
        board.port = bound.rsplit_once(':').unwrap().1.parse().unwrap();
        board
    }

    fn wait_for_log(&self, text: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let found = self
                .log
                .lock()
                .unwrap()
                .iter()
                .find(|l| l.contains(text))
                .cloned();
            if let Some(line) = found {
                return line;
            }
            assert!(Instant::now() < deadline, "no log line with {text:?}");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn add_member(&self, name: &str) -> Issued {
        let output = choreography(self.dir.path())
            .args(["member", "add", "--json", "--name", name])
            .output()
            .unwrap();
        assert!(output.status.success());
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        Issued {
            id: value["id"].as_str().unwrap().to_owned(),
            token: value["token"].as_str().unwrap().to_owned(),
        }
    }

    async fn connect(&self, token: &str) -> Client {
        let uri = format!("http://127.0.0.1:{}/mcp", self.port);
        let config = StreamableHttpClientTransportConfig::with_uri(uri).auth_header(token);
        ().serve(StreamableHttpClientTransport::from_config(config))
            .await
            .unwrap()
    }

    /// A `GET` with the given `Host`: the whole reply, headers and body.
    fn get(&self, path: &str, host: &str) -> String {
        self.get_with(path, host, &[])
    }

    /// A `GET` with the given `Host` and extra headers.
    fn get_with(&self, path: &str, host: &str, headers: &[(&str, &str)]) -> String {
        let mut stream = self.open("GET", path, host, headers);
        let mut reply = Vec::new();
        let _ = stream.read_to_end(&mut reply);
        String::from_utf8_lossy(&reply).into_owned()
    }

    /// A request with another method, and no body.
    fn send(&self, method: &str, path: &str, host: &str) -> String {
        let mut stream = self.open(method, path, host, &[("Content-Length", "0")]);
        let mut reply = Vec::new();
        let _ = stream.read_to_end(&mut reply);
        String::from_utf8_lossy(&reply).into_owned()
    }

    /// A `GET` of an API route on the loopback host: the status code, the content type and the
    /// JSON body.
    fn api(&self, path: &str) -> (u16, String, Value) {
        let reply = self.get(path, &self.local());
        let status = reply.split_whitespace().nth(1).unwrap().parse().unwrap();
        let content_type = header(&reply, "content-type").unwrap_or_default();
        let value = serde_json::from_str(body(&reply)).unwrap_or(Value::Null);
        (status, content_type, value)
    }

    fn request(&self, path: &str, host: &str) -> TcpStream {
        self.open("GET", path, host, &[])
    }

    fn open(&self, method: &str, path: &str, host: &str, headers: &[(&str, &str)]) -> TcpStream {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut extra = String::new();
        for (name, value) in headers {
            let _ = write!(extra, "{name}: {value}\r\n");
        }
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{extra}Connection: close\r\n\r\n"
        )
        .unwrap();
        stream
    }

    fn local(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Opens `/api/events` and waits for its snapshot.
    fn watch(&self) -> Stream {
        let mut stream = Stream {
            reader: BufReader::new(self.request("/api/events", &self.local())),
            seen: String::new(),
        };
        stream.wait_for("\"type\":\"snapshot\"");
        stream
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// An open `/api/events` stream and everything read from it so far.
struct Stream {
    reader: BufReader<TcpStream>,
    seen: String,
}

impl Stream {
    /// Reads until `text` has arrived, for up to ten seconds; returns what has been read.
    fn wait_for(&mut self, text: &str) -> &str {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.seen.contains(text) {
            assert!(
                Instant::now() < deadline,
                "never saw {text:?} in:\n{}",
                self.seen
            );
            let mut line = String::new();
            match self.reader.read_line(&mut line) {
                Ok(0) => panic!("the stream ended before {text:?}:\n{}", self.seen),
                Ok(_) => self.seen.push_str(&line),
                Err(error) => panic!("reading the stream: {error}\n{}", self.seen),
            }
        }
        &self.seen
    }

    /// The `data:` payloads read so far, as JSON.
    fn events(&self) -> Vec<Value> {
        self.seen
            .lines()
            .filter_map(|line| line.strip_prefix("data:"))
            .map(|data| serde_json::from_str(data.trim()).unwrap())
            .collect()
    }
}

async fn call(client: &Client, tool: &str, arguments: Value) -> Value {
    let arguments = arguments.as_object().cloned().unwrap_or_default();
    let params = CallToolRequestParams::new(tool.to_owned()).with_arguments(arguments);
    let result = client.call_tool(params).await.unwrap();
    assert_ne!(result.is_error, Some(true), "{tool} failed: {result:?}");
    result.structured_content.unwrap()
}

/// The header `name` of a raw reply, lower-cased, or `None`.
fn header(reply: &str, name: &str) -> Option<String> {
    let head = reply.split("\r\n\r\n").next()?;
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name)
            .then(|| value.trim().to_owned())
    })
}

/// The body of a raw reply.
fn body(reply: &str) -> &str {
    reply.split_once("\r\n\r\n").map_or("", |(_, body)| body)
}

/// The `/assets/…` paths of the build with this extension, from the files on disk.
fn built_assets(extension: &str) -> Vec<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/dist/assets");
    std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.ends_with(&format!(".{extension}"))
                .then(|| format!("/assets/{name}"))
        })
        .collect()
}

const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
                      connect-src 'self'; img-src 'self' data:; font-src 'self'; \
                      base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

#[cfg(feature = "web")]
#[test]
fn the_console_is_served_on_loopback_with_a_policy_that_allows_nothing_external() {
    let board = Board::start("127.0.0.1:0");
    let reply = board.get("/", &board.local());
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert_eq!(
        header(&reply, "content-type").as_deref(),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        header(&reply, "content-security-policy").as_deref(),
        Some(POLICY)
    );
    assert!(!POLICY.contains("unsafe"));
    assert_eq!(header(&reply, "cache-control").as_deref(), Some("no-store"));
    assert!(body(&reply).contains("<title>choreography</title>"));
    // A name that points here is fine; a name someone else controls is not (DNS rebinding).
    assert!(board.get("/", "localhost:4790").starts_with("HTTP/1.1 200"));
    for path in [
        "/",
        "/api/events",
        "/api/messages?tag=billing",
        "/api/messages/msg_7c2k3d4f5g",
        "/api/threads/msg_7c2k3d4f5g",
        "/api/members/m_7c2k3d",
        "/assets/anything.js",
        "/members/m_7c2k3d",
    ] {
        let reply = board.get(path, "evil.example");
        assert!(reply.starts_with("HTTP/1.1 404"), "{path}: {reply}");
    }
}

#[cfg(feature = "web")]
#[test]
fn hashed_files_are_cached_for_a_year_and_other_files_are_revalidated() {
    let board = Board::start("127.0.0.1:0");
    // The page loads a script, which loads the rest; both kinds are hashed.
    assert!(body(&board.get("/", &board.local())).contains("/assets/"));
    for (extension, content_type) in [
        ("js", "text/javascript; charset=utf-8"),
        ("css", "text/css; charset=utf-8"),
    ] {
        let path = built_assets(extension)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("the build has no .{extension} file"));
        let reply = board.get(&path, &board.local());
        assert!(reply.starts_with("HTTP/1.1 200"), "{path}: {reply}");
        assert_eq!(
            header(&reply, "content-type").as_deref(),
            Some(content_type)
        );
        assert_eq!(
            header(&reply, "cache-control").as_deref(),
            Some("public, max-age=31536000, immutable")
        );
        assert_eq!(
            header(&reply, "content-security-policy").as_deref(),
            Some(POLICY)
        );
        let etag = header(&reply, "etag").expect("a hashed file has an ETag");
        assert!(etag.starts_with('"') && etag.len() == 66, "{etag}");
        // The same validator comes back as "not modified", with no body.
        let again = board.get_with(&path, &board.local(), &[("If-None-Match", &etag)]);
        assert!(again.starts_with("HTTP/1.1 304"), "{again}");
        assert_eq!(body(&again), "");
    }
    // A file that isn't hashed is checked again each time, never cached blindly.
    let theme = board.get("/theme.js", &board.local());
    assert!(theme.starts_with("HTTP/1.1 200"), "{theme}");
    assert_eq!(header(&theme, "cache-control").as_deref(), Some("no-cache"));
    assert!(header(&theme, "etag").is_some());
}

#[cfg(feature = "web")]
#[test]
fn every_page_path_gets_index_html_but_a_missing_file_or_api_route_is_a_404() {
    let board = Board::start("127.0.0.1:0");
    let index = body(&board.get("/", &board.local())).to_owned();
    for path in [
        "/members/m_7c2k3d",
        "/messages/msg_7c2k3d4f5g",
        "/threads/x?tag=a",
        "/nowhere",
    ] {
        let reply = board.get(path, &board.local());
        assert!(reply.starts_with("HTTP/1.1 200"), "{path}: {reply}");
        assert_eq!(body(&reply), index, "{path}");
        assert_eq!(header(&reply, "cache-control").as_deref(), Some("no-store"));
    }
    for path in [
        "/assets/missing-1a2b3c.js",
        "/missing.css",
        "/api/nothing",
        "/api",
        "/mcp/x",
    ] {
        let reply = board.get(path, &board.local());
        assert!(reply.starts_with("HTTP/1.1 404"), "{path}: {reply}");
        assert!(!body(&reply).contains("<title>"), "{path}");
    }
    // Only reading: anything but GET and HEAD is refused.
    let post = board.send("POST", "/members/m_7c2k3d", &board.local());
    assert!(post.starts_with("HTTP/1.1 405"), "{post}");
}

#[cfg(feature = "web")]
#[test]
fn bound_to_another_address_only_mcp_and_health_are_served() {
    let board = Board::start("0.0.0.0:0");
    board.wait_for_log("only /mcp is served");
    assert!(
        board
            .get("/health", &board.local())
            .starts_with("HTTP/1.1 200")
    );
    for path in [
        "/",
        "/api/events",
        "/api/messages?tag=billing",
        "/api/messages/msg_7c2k3d4f5g",
        "/api/threads/msg_7c2k3d4f5g",
        "/api/members/m_7c2k3d",
        "/assets/anything.js",
        "/members/m_7c2k3d",
        "/theme.js",
    ] {
        let reply = board.get(path, &board.local());
        assert!(reply.starts_with("HTTP/1.1 404"), "{path}: {reply}");
    }
}

#[cfg(feature = "web")]
#[tokio::test]
async fn the_stream_carries_what_members_do_and_every_private_message_and_no_token() {
    let board = Board::start("127.0.0.1:0");
    let sender = board.add_member("sender, billing");
    let receiver = board.add_member("receiver, schema");
    let outsider = board.add_member("outsider");
    let mut stream = board.watch();
    let snapshot = &stream.events()[0];
    assert_eq!(snapshot["members"].as_array().unwrap().len(), 3);
    assert_eq!(snapshot["members"][0]["authority"], false);
    assert_eq!(snapshot["messages"], json!([]));

    let a = board.connect(&sender.token).await;
    let b = board.connect(&receiver.token).await;
    call(&a, "status", json!({ "entries": ["editing src/billing"] })).await;
    stream.wait_for("editing src/billing");
    let sent = call(
        &a,
        "send",
        json!({ "short": "public hello", "full": "the long text", "tags": ["billing"] }),
    )
    .await;
    let public_id = sent["id"].as_str().unwrap().to_owned();
    stream.wait_for("public hello");
    let private = call(
        &a,
        "send",
        json!({ "short": "secret plan", "to": [receiver.id.clone()] }),
    )
    .await;
    let private_id = private["id"].as_str().unwrap().to_owned();
    stream.wait_for("secret plan");
    call(
        &b,
        "acknowledge",
        json!({ "ids": [private_id.clone()], "emoji": "👀" }),
    )
    .await;
    stream.wait_for("\"type\":\"acknowledged\"");

    let events = stream.events();
    let message = |id: &str| {
        events
            .iter()
            .find(|event| event["type"] == "message" && event["id"] == id)
            .unwrap_or_else(|| panic!("no message event for {id}"))
    };
    assert_eq!(message(&public_id)["tags"], json!(["billing"]));
    assert_eq!(message(&public_id)["fullChars"], 13);
    assert_eq!(message(&public_id)["to"], Value::Null);
    // The operator sees the private message and who it is for.
    assert_eq!(message(&private_id)["to"], json!([receiver.id]));
    assert_eq!(message(&private_id)["from"]["id"], json!(sender.id));
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "status" && e["id"] == json!(sender.id))
    );
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "member" && e["id"] == json!(sender.id))
    );
    let ack = events.iter().find(|e| e["type"] == "acknowledged").unwrap();
    assert_eq!(ack["emoji"], "👀");
    assert_eq!(ack["id"], json!(receiver.id));

    // A page opened later gets all of it, private included, in its snapshot.
    let later = board.watch();
    let snapshot = &later.events()[0];
    let ids: Vec<&Value> = snapshot["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["id"])
        .collect();
    assert_eq!(ids, [&json!(private_id), &json!(public_id)]);
    assert_eq!(snapshot["members"].as_array().unwrap().len(), 3);

    // No token, in either stream.
    for token in [&sender.token, &receiver.token, &outsider.token] {
        assert!(!stream.seen.contains(token.as_str()));
        assert!(!later.seen.contains(token.as_str()));
    }
    assert!(!stream.seen.to_lowercase().contains("token"));
    assert!(!later.seen.to_lowercase().contains("token"));
}

#[cfg(feature = "web")]
#[tokio::test]
async fn the_snapshot_has_the_overview_and_the_stream_keeps_it_current() {
    let board = Board::start("127.0.0.1:0");
    let sender = board.add_member("sender");
    let receiver = board.add_member("receiver");
    let quiet = board.add_member("never connects");
    let first = board.watch();
    assert_eq!(
        first.events()[0]["overview"],
        json!({ "activeMembers": 0, "pendingMessages": 0, "messagesLastDay": 0 })
    );

    let a = board.connect(&sender.token).await;
    let b = board.connect(&receiver.token).await;
    call(&a, "send", json!({ "short": "for everyone" })).await;
    let private = call(
        &a,
        "send",
        json!({ "short": "for you", "to": [receiver.id.clone()] }),
    )
    .await;
    let private_id = private["id"].as_str().unwrap().to_owned();

    // Two members made requests, two messages were sent, one is waiting on its reader.
    let mut stream = board.watch();
    let overview = stream.events()[0]["overview"].clone();
    assert_eq!(
        overview,
        json!({ "activeMembers": 2, "pendingMessages": 1, "messagesLastDay": 2 })
    );

    // Acknowledging it changes the numbers, and the stream says so without being asked.
    call(&b, "acknowledge", json!({ "ids": [private_id] })).await;
    stream.wait_for("\"pendingMessages\":0");
    let latest = stream
        .events()
        .into_iter()
        .rfind(|event| event["type"] == "overview")
        .expect("an overview event");
    assert_eq!(latest["overview"]["pendingMessages"], 0);
    assert_eq!(latest["overview"]["activeMembers"], 2);
    assert!(!stream.seen.contains(&quiet.token));
}

/// The receipts of a message by the id of the member they are about.
#[cfg(feature = "web")]
fn receipts_by_member(detail: &Value) -> std::collections::BTreeMap<String, Value> {
    detail["receipts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|receipt| {
            (
                receipt["member"]["id"].as_str().unwrap().to_owned(),
                receipt.clone(),
            )
        })
        .collect()
}

#[cfg(feature = "web")]
#[tokio::test]
async fn a_message_comes_with_its_full_text_and_how_far_it_got_with_each_recipient() {
    let board = Board::start("127.0.0.1:0");
    let sender = board.add_member("sender");
    let quiet = board.add_member("never connects");
    let reader = board.add_member("reads it");
    let acker = board.add_member("acknowledges it");
    let replier = board.add_member("replies to it");
    let a = board.connect(&sender.token).await;
    let sent = call(
        &a,
        "send",
        json!({
            "short": "please look <b>now</b>",
            "full": "the long text\nover two lines",
            "tags": ["review", "billing"],
            "to": [quiet.id, reader.id, acker.id, replier.id],
        }),
    )
    .await;
    let id = sent["id"].as_str().unwrap().to_owned();
    let path = format!("/api/messages/{id}");

    // Stored and visible to all four, and nobody has done anything yet.
    let (status, content_type, detail) = board.api(&path);
    assert_eq!(status, 200);
    assert_eq!(content_type, "application/json");
    assert_eq!(detail["id"], json!(id));
    assert_eq!(detail["from"]["id"], json!(sender.id));
    assert_eq!(detail["short"], "please look <b>now</b>");
    assert_eq!(detail["full"], "the long text\nover two lines");
    assert_eq!(detail["tags"], json!(["billing", "review"]));
    assert_eq!(detail["replyTo"], Value::Null);
    assert_eq!(detail["thread"], json!(id));
    let mut recipients: Vec<&str> = detail["to"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap())
        .collect();
    recipients.sort_unstable();
    let mut want = [&quiet.id, &reader.id, &acker.id, &replier.id].map(String::as_str);
    want.sort_unstable();
    assert_eq!(recipients, want);
    let receipts = receipts_by_member(&detail);
    assert_eq!(receipts.len(), 4);
    assert!(receipts.values().all(|r| r["state"] == "delivered"));
    assert_eq!(receipts[&quiet.id]["member"]["name"], "never connects");

    // One reads, one acknowledges with an emoji, one replies; the fourth does nothing.
    let b = board.connect(&reader.token).await;
    call(&b, "read", json!({})).await;
    let c = board.connect(&acker.token).await;
    call(&c, "acknowledge", json!({ "ids": [id], "emoji": "👀" })).await;
    let d = board.connect(&replier.token).await;
    let reply = call(&d, "send", json!({ "short": "on it", "reply_to": id })).await;

    let (_, _, detail) = board.api(&path);
    let receipts = receipts_by_member(&detail);
    assert_eq!(receipts[&quiet.id]["state"], "delivered");
    assert_eq!(receipts[&reader.id]["state"], "seen");
    assert_eq!(receipts[&acker.id]["state"], "acknowledged");
    assert_eq!(receipts[&acker.id]["emoji"], "👀");
    assert_eq!(receipts[&replier.id]["state"], "replied");
    assert!(receipts[&reader.id].get("emoji").is_none());
    for receipt in receipts.values() {
        assert!(receipt["at"].as_str().unwrap().ends_with('Z'), "{receipt}");
    }
    // The author's `read` says the same: one definition of how far a message got.
    let read = call(&a, "read", json!({ "ids": [id] })).await;
    let sorted = |receipts: &Value| {
        let mut receipts = receipts.as_array().unwrap().clone();
        receipts.sort_by_key(|r| r["member"]["id"].as_str().unwrap().to_owned());
        receipts
    };
    assert_eq!(
        sorted(&read["messages"][0]["receipts"]),
        sorted(&detail["receipts"])
    );

    // A reply is a message too, and the operator sees it.
    let (_, _, reply) = board.api(&format!("/api/messages/{}", reply["id"].as_str().unwrap()));
    assert_eq!(reply["replyTo"], json!(id));
    assert_eq!(reply["thread"], json!(id));
    assert_eq!(reply["full"], Value::Null);
    // No token, in anything the console is sent.
    for issued in [&sender, &quiet, &reader, &acker, &replier] {
        for text in [detail.to_string(), reply.to_string()] {
            assert!(!text.contains(issued.token.as_str()));
            assert!(!text.to_lowercase().contains("token"));
        }
    }
}

#[cfg(feature = "web")]
#[tokio::test]
async fn a_public_message_has_receipts_only_for_members_it_was_for_through_a_mention() {
    let board = Board::start("127.0.0.1:0");
    let sender = board.add_member("sender");
    let mentioned = board.add_member("mentioned");
    let follower = board.add_member("follows billing");
    let a = board.connect(&sender.token).await;
    let f = board.connect(&follower.token).await;
    call(&f, "profile", json!({ "follows": ["billing"] })).await;
    let sent = call(
        &a,
        "send",
        json!({ "short": format!("hello @{}", mentioned.id), "tags": ["billing"] }),
    )
    .await;
    let (status, _, detail) = board.api(&format!("/api/messages/{}", sent["id"].as_str().unwrap()));
    assert_eq!(status, 200);
    assert_eq!(detail["to"], Value::Null);
    let receipts = receipts_by_member(&detail);
    assert_eq!(receipts.keys().collect::<Vec<_>>(), [&mentioned.id]);
    assert_eq!(receipts[&mentioned.id]["state"], "delivered");
}

#[cfg(feature = "web")]
#[tokio::test]
async fn a_thread_is_every_message_oldest_first_with_its_acknowledgements() {
    let board = Board::start("127.0.0.1:0");
    let a = board.add_member("author");
    let b = board.add_member("second");
    let c = board.add_member("third");
    let ca = board.connect(&a.token).await;
    let cb = board.connect(&b.token).await;
    let cc = board.connect(&c.token).await;
    let root = call(
        &ca,
        "send",
        json!({ "short": "the root", "to": [b.id, c.id] }),
    )
    .await;
    let root_id = root["id"].as_str().unwrap().to_owned();
    // Another thread in between must not leak in.
    call(&ca, "send", json!({ "short": "elsewhere" })).await;
    let first = call(
        &cb,
        "send",
        json!({ "short": "first reply", "reply_to": root_id }),
    )
    .await;
    let first_id = first["id"].as_str().unwrap().to_owned();
    call(
        &cc,
        "acknowledge",
        json!({ "ids": [root_id], "emoji": "🙌" }),
    )
    .await;
    let second = call(
        &ca,
        "send",
        json!({ "short": "second reply", "reply_to": first_id }),
    )
    .await;
    let second_id = second["id"].as_str().unwrap().to_owned();

    let (status, content_type, thread) = board.api(&format!("/api/threads/{root_id}"));
    assert_eq!(status, 200);
    assert_eq!(content_type, "application/json");
    assert_eq!(thread["id"], json!(root_id));
    let messages = thread["messages"].as_array().unwrap();
    let ids: Vec<&Value> = messages.iter().map(|m| &m["id"]).collect();
    assert_eq!(ids, [&json!(root_id), &json!(first_id), &json!(second_id)]);
    assert_eq!(messages[1]["replyTo"], json!(root_id));
    assert_eq!(messages[2]["replyTo"], json!(first_id));
    assert!(messages.iter().all(|m| m["thread"] == json!(root_id)));
    // B's reply acknowledged the root without an emoji; C then acknowledged it with one.
    let acks = messages[0]["acknowledgements"].as_array().unwrap();
    assert_eq!(acks.len(), 2);
    assert_eq!(acks[0]["member"]["id"], json!(b.id));
    assert_eq!(acks[0]["emoji"], Value::Null);
    assert_eq!(acks[1]["member"]["id"], json!(c.id));
    assert_eq!(acks[1]["emoji"], "🙌");
    assert_eq!(acks[1]["member"]["name"], "third");
    // No token, in anything the console is sent.
    assert!(!thread.to_string().to_lowercase().contains("token"));
    for member in [&a, &b, &c] {
        assert!(!thread.to_string().contains(&member.token));
    }
}

#[cfg(feature = "web")]
#[test]
fn an_unknown_message_thread_or_member_is_a_problem_json_404_with_a_stable_code() {
    let board = Board::start("127.0.0.1:0");
    for (path, code) in [
        ("/api/messages/msg_0000000000", "message_not_found"),
        ("/api/messages/anything-at-all", "message_not_found"),
        ("/api/threads/msg_0000000000", "thread_not_found"),
        ("/api/members/m_000000", "member_not_found"),
        ("/api/members/anything-at-all", "member_not_found"),
    ] {
        let reply = board.get(path, &board.local());
        assert!(reply.starts_with("HTTP/1.1 404"), "{path}: {reply}");
        assert_eq!(
            header(&reply, "content-type").as_deref(),
            Some("application/problem+json")
        );
        let problem: Value = serde_json::from_str(body(&reply)).unwrap();
        assert_eq!(problem["code"], code);
        assert_eq!(problem["status"], 404);
        assert!(problem["title"].is_string());
        assert!(problem["type"].as_str().unwrap().ends_with(code));
    }
    // Only reading.
    let post = board.send("POST", "/api/messages/msg_0000000000", &board.local());
    assert!(post.starts_with("HTTP/1.1 405"), "{post}");
    let post = board.send("POST", "/api/members/m_000000", &board.local());
    assert!(post.starts_with("HTTP/1.1 405"), "{post}");
}

/// The ids of the messages in a list of a member's, in the order sent.
fn ids_of(messages: &Value) -> Vec<String> {
    messages
        .as_array()
        .unwrap()
        .iter()
        .map(|message| message["id"].as_str().unwrap().to_owned())
        .collect()
}

#[cfg(feature = "web")]
#[tokio::test]
async fn a_members_pending_list_follows_sends_and_acknowledgements_and_its_inbox_counts_agree() {
    let board = Board::start("127.0.0.1:0");
    let sender = board.add_member("sender, billing");
    let receiver = board.add_member("receiver, schema");
    let idle = board.add_member("never connects");
    let a = board.connect(&sender.token).await;
    let b = board.connect(&receiver.token).await;
    call(&b, "profile", json!({ "follows": ["billing", "ops"] })).await;
    call(
        &b,
        "status",
        json!({ "entries": ["reading the schema", "idle soon"] }),
    )
    .await;
    let path = format!("/api/members/{}", receiver.id);

    // Nothing for it yet.
    let (status, content_type, empty) = board.api(&path);
    assert_eq!((status, content_type.as_str()), (200, "application/json"));
    assert_eq!(empty["id"], json!(receiver.id));
    assert_eq!(empty["name"], "receiver, schema");
    assert_eq!(empty["authority"], false);
    assert_eq!(empty["follows"], json!(["billing", "ops"]));
    assert_eq!(empty["status"], json!(["reading the schema", "idle soon"]));
    assert!(
        empty["lastSeen"].as_str().unwrap().ends_with('Z'),
        "{empty}"
    );
    assert_eq!(
        empty["inbox"],
        json!({ "new": 0, "pending": 0, "following": {} })
    );
    assert_eq!(empty["pending"], json!([]));
    assert_eq!(empty["sent"], json!([]));

    let first = call(&a, "send", json!({ "short": "first", "to": [receiver.id] })).await;
    let second = call(
        &a,
        "send",
        json!({ "short": "second", "to": [receiver.id] }),
    )
    .await;
    let public = call(&a, "send", json!({ "short": "news", "tags": ["billing"] })).await;
    let [first, second, public] = [first, second, public].map(|sent| sent["id"].to_string());
    let [first, second, public] =
        [first, second, public].map(|quoted| serde_json::from_str::<String>(&quoted).unwrap());

    // Newest first; the public message isn't for it, but its tag is followed.
    let (_, _, member) = board.api(&path);
    assert_eq!(ids_of(&member["pending"]), [second.clone(), first.clone()]);
    assert_eq!(member["pending"][0]["short"], "second");
    assert_eq!(member["pending"][0]["from"]["id"], json!(sender.id));
    assert_eq!(
        member["inbox"],
        json!({ "new": 2, "pending": 2, "following": { "billing": 1 } })
    );
    // Looking changes nothing: the same again, and then the member's own result agrees.
    let (_, _, again) = board.api(&path);
    assert_eq!(again["inbox"], member["inbox"]);
    let result = call(&b, "board", json!({})).await;
    let inbox = &result["inbox"];
    assert_eq!(inbox["new"].as_array().unwrap().len(), 2);
    assert_eq!(inbox["pending"], member["inbox"]["pending"]);
    assert_eq!(inbox["following"], member["inbox"]["following"]);
    // Carried now, so nothing is new; both still wait for an acknowledgement.
    let (_, _, member) = board.api(&path);
    assert_eq!(
        member["inbox"],
        json!({ "new": 0, "pending": 2, "following": { "billing": 1 } })
    );

    // Acknowledging one shrinks the list.
    call(&b, "acknowledge", json!({ "ids": [first], "emoji": "👀" })).await;
    let (_, _, member) = board.api(&path);
    assert_eq!(ids_of(&member["pending"]), std::slice::from_ref(&second));
    let result = call(&b, "board", json!({})).await;
    assert_eq!(result["inbox"]["pending"], member["inbox"]["pending"]);
    assert_eq!(member["inbox"]["pending"], 1);

    // A reply acknowledges what it answers, and is something the member sent.
    let reply = call(&b, "send", json!({ "short": "done", "reply_to": second })).await;
    let reply = reply["id"].as_str().unwrap().to_owned();
    let (_, _, member) = board.api(&path);
    assert_eq!(member["pending"], json!([]));
    assert_eq!(member["inbox"]["pending"], 0);
    assert_eq!(ids_of(&member["sent"]), std::slice::from_ref(&reply));
    assert_eq!(member["sent"][0]["replyTo"], json!(second));

    // What the sender sent, newest first, public and private alike; and a member that never made
    // a request has no last seen.
    let (_, _, sender_view) = board.api(&format!("/api/members/{}", sender.id));
    assert_eq!(
        ids_of(&sender_view["sent"]),
        [public.clone(), second.clone(), first.clone()]
    );
    assert_eq!(sender_view["sent"][1]["to"], json!([receiver.id]));
    assert_eq!(sender_view["sent"][0]["to"], Value::Null);
    let (_, _, quiet) = board.api(&format!("/api/members/{}", idle.id));
    assert_eq!(quiet["lastSeen"], Value::Null);
    assert_eq!(quiet["status"], json!([]));
    assert_eq!(quiet["follows"], json!([]));

    // No token, or hash of one, in anything.
    for issued in [&sender, &receiver, &idle] {
        let (_, _, view) = board.api(&format!("/api/members/{}", issued.id));
        for text in [view.to_string(), member.to_string()] {
            assert!(!text.contains(issued.token.as_str()));
            assert!(!text.to_lowercase().contains("token"));
            assert!(!text.to_lowercase().contains("hash"));
        }
    }
}

/// A board with a rate limit high enough to send a few dozen messages in a test.
#[cfg(feature = "web")]
fn busy_board() -> Board {
    Board::start_with(
        "127.0.0.1:0",
        &[
            ("CHOREOGRAPHY_RATE_LIMIT__PER_MEMBER_BURST", "1000"),
            ("CHOREOGRAPHY_RATE_LIMIT__PER_MEMBER_PER_SECOND", "1000"),
        ],
    )
}

/// The ids in a page of `/api/messages`.
#[cfg(feature = "web")]
fn page_ids(page: &Value) -> Vec<String> {
    ids_of(&page["items"])
}

/// A page of `/api/messages?{query}`, which must be a 200.
#[cfg(feature = "web")]
fn page(board: &Board, query: &str) -> Value {
    let (status, content_type, page) = board.api(&format!("/api/messages?{query}"));
    assert_eq!(status, 200, "{query}: {page}");
    assert_eq!(content_type, "application/json");
    page
}

#[cfg(feature = "web")]
async fn send(client: &Client, args: Value) -> String {
    call(client, "send", args).await["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[cfg(feature = "web")]
#[tokio::test]
async fn the_message_list_filters_by_tag_author_privacy_pending_and_words_alone_and_together() {
    let board = busy_board();
    let ann = board.add_member("ann");
    let bob = board.add_member("bob");
    let cy = board.add_member("cy");
    let a = board.connect(&ann.token).await;
    let b = board.connect(&bob.token).await;
    let c = board.connect(&cy.token).await;
    let m1 = send(
        &a,
        json!({ "short": "the invoice was fixed", "tags": ["billing"] }),
    )
    .await;
    let m2 = send(
        &b,
        json!({ "short": "deploy is green", "tags": ["ops", "billing"] }),
    )
    .await;
    let m3 = send(
        &a,
        json!({ "short": "secret invoice talk", "to": [bob.id] }),
    )
    .await;
    let m4 = send(
        &c,
        json!({ "short": "lunch?", "full": "pizza, long text about invoices" }),
    )
    .await;
    let m5 = send(
        &b,
        json!({ "short": "for cy", "to": [cy.id], "tags": ["ops"] }),
    )
    .await;
    // Bob acknowledges m3, so it is pending for nobody. m5 is pending for cy.
    call(&b, "acknowledge", json!({ "ids": [m3] })).await;

    // No filter: everything, private ones included, newest first, and nothing more to fetch.
    let all = page(&board, "");
    assert_eq!(
        page_ids(&all),
        [
            m5.as_str(),
            m4.as_str(),
            m3.as_str(),
            m2.as_str(),
            m1.as_str()
        ]
    );
    assert_eq!(all["nextCursor"], Value::Null);
    assert_eq!(all["items"][2]["to"], json!([bob.id]));

    let ids = |query: &str| page_ids(&page(&board, query));
    assert_eq!(ids("tag=billing"), [m2.as_str(), m1.as_str()]);
    assert_eq!(ids("tag=ops"), [m5.as_str(), m2.as_str()]);
    assert_eq!(ids("tag=nothing"), Vec::<String>::new());
    assert_eq!(ids(&format!("from={}", ann.id)), [m3.as_str(), m1.as_str()]);
    assert_eq!(ids("private=true"), [m5.as_str(), m3.as_str()]);
    assert_eq!(
        ids("private=false"),
        [m4.as_str(), m2.as_str(), m1.as_str()]
    );
    assert_eq!(ids("pending=true"), [m5.as_str()]);
    assert_eq!(
        ids("pending=false"),
        [m4.as_str(), m3.as_str(), m2.as_str(), m1.as_str()]
    );
    // Words go through the index: stemmed, found in the full text too, newest first.
    assert_eq!(ids("q=invoice"), [m4.as_str(), m3.as_str(), m1.as_str()]);
    assert_eq!(ids("q=invoices%20pizza"), [m4.as_str()]);
    assert_eq!(ids("q=fix"), [m1.as_str()]);
    // Together, with "and".
    assert_eq!(ids(&format!("tag=billing&from={}", bob.id)), [m2.as_str()]);
    assert_eq!(ids("tag=ops&private=true"), [m5.as_str()]);
    assert_eq!(ids("q=invoice&private=true"), [m3.as_str()]);
    assert_eq!(ids("q=invoice&private=false&tag=billing"), [m1.as_str()]);
    assert_eq!(
        ids(&format!("q=invoice&from={}&private=false", ann.id)),
        [m1.as_str()]
    );
    assert_eq!(ids("pending=true&private=false"), Vec::<String>::new());
    // Empty values are the same as absent ones.
    assert_eq!(
        ids("tag=&from=&private=&pending=&q=&cursor=&limit="),
        page_ids(&all)
    );
    // No token, in anything the console is sent.
    for issued in [&ann, &bob, &cy] {
        assert!(!all.to_string().contains(&issued.token));
    }
    assert!(!all.to_string().to_lowercase().contains("token"));
}

#[cfg(feature = "web")]
#[tokio::test]
async fn walking_the_pages_misses_and_repeats_nothing_while_messages_are_sent() {
    let board = busy_board();
    let ann = board.add_member("ann");
    let a = board.connect(&ann.token).await;
    for n in 0..23 {
        let tags = if n % 2 == 0 {
            json!(["even"])
        } else {
            json!([])
        };
        send(&a, json!({ "short": format!("walk {n}"), "tags": tags })).await;
    }
    let mut late = 0;
    for query in ["", "q=walk", "tag=even"] {
        // What there is before the walk starts: it must be walked, whole and in order.
        let before = page_ids(&page(&board, &format!("{query}&limit=200")));
        assert!(before.len() >= 12, "{query}");
        let mut walked = Vec::new();
        let mut cursor = String::new();
        loop {
            let next_page = page(&board, &format!("{query}&limit=5&cursor={cursor}"));
            walked.extend(page_ids(&next_page));
            if walked.len() == 5 {
                // Sent mid-walk, newer than anything a cursor stops at.
                for _ in 0..3 {
                    late += 1;
                    send(
                        &a,
                        json!({ "short": format!("walk late {late}"), "tags": ["even"] }),
                    )
                    .await;
                }
            }
            let Some(next) = next_page["nextCursor"].as_str() else {
                break;
            };
            // A full page when there is more, and an opaque, URL-safe cursor.
            assert_eq!(next_page["items"].as_array().unwrap().len(), 5);
            assert!(
                next.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            );
            cursor = next.to_owned();
        }
        assert_eq!(walked, before, "{query}");
    }
}

/// The ids of the threads in a page of `/api/threads?{query}`, which must be a 200.
#[cfg(feature = "web")]
fn thread_ids(board: &Board, query: &str) -> Vec<String> {
    let (status, content_type, page) = board.api(&format!("/api/threads?{query}"));
    assert_eq!(status, 200, "{query}: {page}");
    assert_eq!(content_type, "application/json");
    ids_of(&page["items"])
}

#[cfg(feature = "web")]
#[tokio::test]
async fn the_thread_list_is_whole_threads_by_latest_message_with_who_is_in_them() {
    let board = busy_board();
    let ann = board.add_member("ann");
    let bob = board.add_member("bob");
    let cy = board.add_member("cy");
    let a = board.connect(&ann.token).await;
    let b = board.connect(&bob.token).await;
    let c = board.connect(&cy.token).await;
    let billing = send(
        &a,
        json!({ "short": "invoices broke", "tags": ["billing"] }),
    )
    .await;
    let secret = send(&a, json!({ "short": "between us", "to": [bob.id] })).await;
    let lunch = send(&c, json!({ "short": "lunch?" })).await;
    // Bob answers the billing thread, which makes it the most recently active.
    let fixed = send(
        &b,
        json!({ "short": "fixed the rounding", "reply_to": billing, "tags": ["done"] }),
    )
    .await;
    call(&a, "acknowledge", json!({ "ids": [fixed], "emoji": "🎉" })).await;

    let (_, _, all) = board.api("/api/threads");
    assert_eq!(all["nextCursor"], Value::Null);
    let items = all["items"].as_array().unwrap();
    let ids: Vec<&str> = items.iter().map(|t| t["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [billing.as_str(), lunch.as_str(), secret.as_str()]);

    let thread = &items[0];
    assert_eq!(thread["first"]["id"], json!(billing));
    assert_eq!(thread["latest"]["id"], json!(fixed));
    assert_eq!(thread["latest"]["replyTo"], json!(billing));
    assert_eq!(thread["messages"], 2);
    // Bob's reply acknowledged the root, so only Bob's reply is awaiting anyone: Ann has now
    // acknowledged it too.
    assert_eq!(thread["pending"], 0);
    assert_eq!(thread["tags"], json!(["billing", "done"]));
    let authors: Vec<&Value> = thread["participants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["id"])
        .collect();
    assert_eq!(authors, [&json!(ann.id), &json!(bob.id)]);
    assert_eq!(thread["participants"][1]["name"], "bob");
    // A private thread says who is in its group, and what is waiting for them.
    assert_eq!(items[2]["first"]["to"], json!([bob.id]));
    assert_eq!(items[2]["pending"], 1);
    assert_eq!(items[1]["messages"], 1);

    // A filter picks threads by any one of their messages and shows each whole.
    assert_eq!(thread_ids(&board, "tag=done"), [billing.as_str()]);
    assert_eq!(thread_ids(&board, "q=invoices"), [billing.as_str()]);
    assert_eq!(thread_ids(&board, "q=rounding"), [billing.as_str()]);
    let (_, _, rounding) = board.api("/api/threads?q=rounding");
    assert_eq!(rounding["items"][0]["messages"], 2);
    assert_eq!(thread_ids(&board, "private=true"), [secret.as_str()]);
    assert_eq!(
        thread_ids(&board, "private=false"),
        [billing.as_str(), lunch.as_str()]
    );
    assert_eq!(thread_ids(&board, "pending=true"), [secret.as_str()]);
    assert_eq!(
        thread_ids(&board, &format!("from={}", bob.id)),
        [billing.as_str()]
    );
    assert_eq!(
        thread_ids(&board, &format!("from={}", cy.id)),
        [lunch.as_str()]
    );
    assert_eq!(thread_ids(&board, "tag=nothing"), Vec::<String>::new());

    // Paging by latest message misses and repeats nothing.
    let (_, _, first) = board.api("/api/threads?limit=2");
    assert_eq!(ids_of(&first["items"]), [billing.as_str(), lunch.as_str()]);
    let cursor = first["nextCursor"].as_str().unwrap();
    let (_, _, second) = board.api(&format!("/api/threads?limit=2&cursor={cursor}"));
    assert_eq!(ids_of(&second["items"]), [secret.as_str()]);
    assert_eq!(second["nextCursor"], Value::Null);
    // A bad parameter is the same 422 as for messages.
    let reply = board.get("/api/threads?limit=0", &board.local());
    assert!(reply.starts_with("HTTP/1.1 422"), "{reply}");
    // No token, in anything the console is sent.
    for issued in [&ann, &bob, &cy] {
        assert!(!all.to_string().contains(&issued.token));
    }
}

#[cfg(feature = "web")]
#[test]
fn a_bad_parameter_is_a_422_problem_json_that_names_it() {
    let board = Board::start("127.0.0.1:0");
    let too_long = format!("q={}", "w".repeat(201));
    for (query, parameter) in [
        ("cursor=garbage!", "cursor"),
        // Valid base64 that says something else: `seq:0`, `seq:-3`, `not a seq`.
        ("cursor=c2VxOjA", "cursor"),
        ("cursor=c2VxOi0z", "cursor"),
        ("cursor=bm90IGEgc2Vx", "cursor"),
        ("limit=0", "limit"),
        ("limit=201", "limit"),
        ("limit=-1", "limit"),
        ("limit=ten", "limit"),
        ("limit=5&limit=6", "limit"),
        ("private=maybe", "private"),
        ("private=1", "private"),
        ("pending=yes", "pending"),
        (too_long.as_str(), "q"),
        ("nope=1", "query"),
    ] {
        let reply = board.get(&format!("/api/messages?{query}"), &board.local());
        assert!(reply.starts_with("HTTP/1.1 422"), "{query}: {reply}");
        assert_eq!(
            header(&reply, "content-type").as_deref(),
            Some("application/problem+json")
        );
        let problem: Value = serde_json::from_str(body(&reply)).unwrap();
        assert_eq!(problem["code"], "invalid_parameter", "{query}");
        assert_eq!(problem["status"], 422);
        assert_eq!(problem["parameter"], parameter, "{query}");
        assert!(problem["detail"].as_str().unwrap().contains(parameter));
    }
    // A well-formed cursor past everything is an empty page, and the largest limit is fine.
    // `seq:7` in base64url.
    let (status, _, page) = board.api("/api/messages?cursor=c2VxOjc&limit=200");
    assert_eq!(status, 200);
    assert_eq!(page, json!({ "items": [], "nextCursor": null }));
    // Only reading.
    let post = board.send("POST", "/api/messages", &board.local());
    assert!(post.starts_with("HTTP/1.1 405"), "{post}");
}

#[cfg(feature = "web")]
#[tokio::test]
async fn search_words_are_only_words_whatever_characters_they_hold() {
    let board = Board::start("127.0.0.1:0");
    let ann = board.add_member("ann");
    let a = board.connect(&ann.token).await;
    let id = send(&a, json!({ "short": "cats AND dogs, near (the) fence" })).await;
    for query in [
        "AND",
        "OR",
        "NOT",
        "NEAR",
        "a*",
        "%22",
        "%22%22",
        "-cats",
        "cats:",
        "%5Ecats",
        "(",
        ")",
        "*",
        "-",
        "%22unbalanced",
        "cats%20OR",
        "NEAR(a%20b)",
        "short:cats",
        "%27%3B--",
        "%F0%9F%90%88",
    ] {
        let (status, _, page) = board.api(&format!("/api/messages?q={query}"));
        assert_eq!(status, 200, "{query}: {page}");
        assert!(page["items"].is_array(), "{query}");
    }
    // Operators are words: AND matches the word, not a conjunction; a word with no match is
    // empty; a query with no word in it is no filter.
    assert_eq!(page_ids(&page(&board, "q=AND")), [id.as_str()]);
    assert_eq!(
        page_ids(&page(&board, "q=cats%20OR%20birds")),
        Vec::<String>::new()
    );
    assert_eq!(page_ids(&page(&board, "q=-")), [id.as_str()]);
    assert_eq!(page_ids(&page(&board, "q=fence%20near")), [id.as_str()]);
}

#[cfg(feature = "web")]
#[cfg(unix)]
#[test]
fn the_stream_ends_when_the_server_is_stopped() {
    let mut board = Board::start("127.0.0.1:0");
    let mut stream = board.watch();
    let stopped = std::process::Command::new("kill")
        .args(["-INT", &board.child.id().to_string()])
        .status()
        .unwrap();
    assert!(stopped.success());
    // The stream reaches its end, and the server exits cleanly, instead of waiting on the page.
    let mut rest = String::new();
    let _ = stream.reader.read_to_string(&mut rest);
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = board.child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "the server didn't stop");
        std::thread::sleep(Duration::from_millis(25));
    };
    assert!(status.success());
}

#[cfg(not(feature = "web"))]
#[test]
fn without_the_web_feature_only_mcp_and_health_are_served_even_on_loopback() {
    let board = Board::start("127.0.0.1:0");
    assert!(
        board
            .get("/health", &board.local())
            .starts_with("HTTP/1.1 200")
    );
    for path in [
        "/",
        "/api/events",
        "/api/messages?tag=billing",
        "/api/messages/msg_7c2k3d4f5g",
        "/api/threads/msg_7c2k3d4f5g",
        "/api/members/m_7c2k3d",
        "/assets/anything.js",
        "/members/m_7c2k3d",
        "/theme.js",
    ] {
        let reply = board.get(path, &board.local());
        assert!(reply.starts_with("HTTP/1.1 404"), "{path}: {reply}");
    }
}
