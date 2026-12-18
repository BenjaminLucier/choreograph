//! Trace export, through the binary and a tiny OTLP receiver.

#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rmcp::ServiceExt;
use rmcp::model::CallToolRequestParams;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::{Value, json};

mod common;

use common::choreography;

/// What an OTLP/HTTP receiver was sent: the request path and body of each POST.
type Posts = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// Accepts connections on a free port and records every POST, answering 200 with an empty body.
fn receiver() -> (u16, Posts) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let posts = Posts::default();
    let kept = Arc::clone(&posts);
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let kept = Arc::clone(&kept);
            std::thread::spawn(move || serve_posts(stream, &kept));
        }
    });
    (port, posts)
}

/// Reads requests (with a `Content-Length` body) off one connection until it closes.
fn serve_posts(mut stream: TcpStream, posts: &Posts) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    loop {
        let mut request_line = String::new();
        if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
            return;
        }
        let path = request_line.split_whitespace().nth(1).unwrap_or_default();
        let mut length = 0;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).unwrap();
            let header = header.trim_end().to_lowercase();
            if header.is_empty() {
                break;
            }
            if let Some(value) = header.strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        posts.lock().unwrap().push((path.to_owned(), body));
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
    }
}

/// Kills the server when the test ends, however it ends.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts `choreography serve` in `dir` with `env` set, and returns it with its port.
fn serve(dir: &Path, env: &[(&str, String)]) -> (Server, u16) {
    let mut command = choreography(dir);
    for (key, value) in env {
        command.env(key, value);
    }
    let mut child = command
        .args(["serve", "--addr", "127.0.0.1:0"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let server = Server(child);
    let port = loop {
        let line = lines.next().expect("the server listens").unwrap();
        if let Some((_, rest)) = line.split_once("addr=127.0.0.1:") {
            break rest.split_whitespace().next().unwrap().parse().unwrap();
        }
    };
    // Keeps reading, so the server never blocks writing its log.
    std::thread::spawn(move || lines.for_each(drop));
    (server, port)
}

fn member_add(dir: &Path) -> (String, String) {
    let output = choreography(dir)
        .args(["member", "add", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    (
        value["id"].as_str().unwrap().to_owned(),
        value["token"].as_str().unwrap().to_owned(),
    )
}

/// Whether `haystack` holds `needle`.
fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

/// Sends one message as a new member, then stops the server with Ctrl-C and returns the member's
/// id and whether the server exited cleanly.
async fn send_and_interrupt(dir: &Path, env: &[(&str, String)]) -> (String, bool) {
    let (id, token) = member_add(dir);
    let (mut server, port) = serve(dir, env);
    let uri = format!("http://127.0.0.1:{port}/mcp");
    let config = StreamableHttpClientTransportConfig::with_uri(uri).auth_header(token);
    let client = ().serve(StreamableHttpClientTransport::from_config(config)).await.unwrap();
    let arguments = json!({ "short": "SECRETWORDS in a message", "tags": ["billing"] });
    let params = CallToolRequestParams::new("send".to_owned())
        .with_arguments(arguments.as_object().cloned().unwrap());
    let result = client.call_tool(params).await.unwrap();
    assert_ne!(result.is_error, Some(true), "{result:?}");
    drop(client);

    let status = std::process::Command::new("kill")
        .args(["-INT", &server.0.id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
    let deadline = Instant::now() + Duration::from_secs(20);
    let exit = loop {
        if let Some(exit) = server.0.try_wait().unwrap() {
            break exit;
        }
        assert!(Instant::now() < deadline, "the server did not stop");
        std::thread::sleep(Duration::from_millis(25));
    };
    (id, exit.success())
}

#[tokio::test(flavor = "multi_thread")]
async fn spans_are_exported_and_flushed_on_shutdown_without_message_text() {
    let (port, posts) = receiver();
    let dir = tempfile::tempdir().unwrap();
    let env = [
        ("OTEL_TRACES_EXPORTER", "otlp".to_owned()),
        (
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            format!("http://127.0.0.1:{port}"),
        ),
    ];
    let (member, clean) = send_and_interrupt(dir.path(), &env).await;
    assert!(clean, "the server should exit 0");

    // The batch exporter waits five seconds between sends: whatever is here by now was flushed
    // by the shutdown.
    let posts = posts.lock().unwrap();
    assert!(!posts.is_empty(), "nothing was exported");
    assert!(posts.iter().all(|(path, _)| path == "/v1/traces"));
    let body: Vec<u8> = posts.iter().flat_map(|(_, body)| body.clone()).collect();
    for expected in ["choreography", "tool_call", "send", &member, "ok"] {
        assert!(contains(&body, expected), "no {expected:?} in the export");
    }
    assert!(!contains(&body, "SECRETWORDS"), "message text was exported");
    assert!(!contains(&body, "billing"), "a tag was exported");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_sent_when_the_variables_do_not_ask_for_it() {
    let (port, posts) = receiver();
    let dir = tempfile::tempdir().unwrap();
    // The receiver is listening, but `none` beats an endpoint.
    let env = [
        ("OTEL_TRACES_EXPORTER", "none".to_owned()),
        (
            "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
            format!("http://127.0.0.1:{port}/v1/traces"),
        ),
    ];
    let (_, clean) = send_and_interrupt(dir.path(), &env).await;
    assert!(clean);
    assert!(posts.lock().unwrap().is_empty());
}
