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
        let dir = tempfile::tempdir().unwrap();
        let mut child = choreography(dir.path())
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
        "/assets/anything.js",
        "/members/m_7c2k3d",
        "/theme.js",
    ] {
        let reply = board.get(path, &board.local());
        assert!(reply.starts_with("HTTP/1.1 404"), "{path}: {reply}");
    }
}
