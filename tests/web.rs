//! The operator's web page, through the binary: served on loopback only, and a live stream that
//! sees every message, private ones included, and never a token.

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
use serde_json::{Value, json};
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
        let mut stream = self.request(path, host);
        let mut reply = Vec::new();
        let _ = stream.read_to_end(&mut reply);
        String::from_utf8_lossy(&reply).into_owned()
    }

    fn request(&self, path: &str, host: &str) -> TcpStream {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        stream
    }

    fn local(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Opens `/events` and waits for its snapshot.
    fn watch(&self) -> Stream {
        let mut stream = Stream {
            reader: BufReader::new(self.request("/events", &self.local())),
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

/// An open `/events` stream and everything read from it so far.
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

#[test]
fn the_page_is_served_on_loopback_with_a_policy_that_allows_nothing_external() {
    let board = Board::start("127.0.0.1:0");
    let reply = board.get("/", &board.local());
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(reply.to_lowercase().contains("content-type: text/html"));
    assert!(
        reply
            .to_lowercase()
            .contains("content-security-policy: default-src 'none'")
    );
    assert!(reply.contains("<title>choreography</title>"));
    // A name that points here is fine; a name someone else controls is not (DNS rebinding).
    assert!(board.get("/", "localhost:4790").starts_with("HTTP/1.1 200"));
    assert!(board.get("/", "evil.example").starts_with("HTTP/1.1 404"));
    assert!(
        board
            .get("/events", "evil.example")
            .starts_with("HTTP/1.1 404")
    );
    assert!(
        board
            .get("/messages/msg_0000000000", "evil.example")
            .starts_with("HTTP/1.1 404")
    );
}

#[test]
fn bound_to_another_address_only_mcp_and_health_are_served() {
    let board = Board::start("0.0.0.0:0");
    board.wait_for_log("only /mcp is served");
    assert!(
        board
            .get("/health", &board.local())
            .starts_with("HTTP/1.1 200")
    );
    for path in ["/", "/events", "/messages/msg_0000000000"] {
        let reply = board.get(path, &board.local());
        assert!(reply.starts_with("HTTP/1.1 404"), "{path}: {reply}");
    }
}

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

    // The full text is fetched on demand, for any message.
    let reply = board.get(&format!("/messages/{public_id}"), &board.local());
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(reply.contains(r#""full":"the long text""#), "{reply}");
    let none = board.get("/messages/msg_0000000000", &board.local());
    assert!(none.starts_with("HTTP/1.1 404"));
}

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
