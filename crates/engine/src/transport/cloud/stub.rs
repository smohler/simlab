//! The stub queue: a `TcpListener` on port 0 and hand-written HTTP replies, shared by
//! every test that drives `Cloud` over a real socket. Split out of `cloudtests.rs` at
//! S-40 for the file-length limit — helpers moved verbatim, nothing renamed.
//!
//! A real net service would answer a malformed request just as happily as a correct one
//! and would invent the timing under test, so the stub is the point, not a shortcut.

use super::Operation;
use shared::task_queue::TaskAssignment as QueuedTask;
use crate::graph::Graph;
use crate::parameters::Parameters;
use chrono::{DateTime, Utc};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::JoinHandle;
use std::time::Duration;

/// A queue that answers `replies` in order — one connection per reply — and hands
/// every raw request text back to the test. One connection each, and every reply
/// says `Connection: close`, so a keep-alive client cannot put the second request
/// on the first socket and leave `accept` waiting forever.
pub(super) fn serve(replies: Vec<String>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let handle = std::thread::spawn(move || {
        replies
            .into_iter()
            .map(|reply| {
                let (mut sock, _) = listener.accept().expect("accept");
                let request = read_request(&mut sock);
                sock.write_all(reply.as_bytes()).expect("respond");
                request
            })
            .collect()
    });
    (url, handle)
}

/// `serve`, but every reply is held back by `delay` first — a fleet that is slow to
/// ANSWER, as distinct from a device that is slow to work.
pub(super) fn serve_after(delay: Duration, replies: Vec<String>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let handle = std::thread::spawn(move || {
        replies
            .into_iter()
            .map(|reply| {
                let (mut sock, _) = listener.accept().expect("accept");
                let request = read_request(&mut sock);
                std::thread::sleep(delay);
                sock.write_all(reply.as_bytes()).expect("respond");
                request
            })
            .collect()
    });
    (url, handle)
}

/// A queue that accepts exactly one request and returns `status` with no body.
pub(super) fn stub(status: &str) -> (String, JoinHandle<Vec<String>>) {
    serve(vec![format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")])
}

/// What `/tasks/submit` answers: 202, not 200 (S-115).
pub(super) fn accepted() -> String {
    "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
}

pub(super) fn json_reply(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// A queue that answers `pending` to every poll, forever, so nothing ever settles.
/// Its thread parks in `accept` once the test lets go; what is under test is the host
/// giving up, not the stub shutting down.
pub(super) fn never_answers() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    std::thread::spawn(move || {
        while let Ok((mut sock, _)) = listener.accept() {
            let _ = read_request(&mut sock);
            let _ = sock.write_all(json_reply(PENDING).as_bytes());
        }
    });
    url
}

/// A fleet where ONE task never answers: status polls for `quiet` stay `pending` for as
/// long as the test asks, every other task completes. Loops rather than serving a fixed
/// list because how many polls the host makes before giving up is a timing question no
/// test should pin.
pub(super) fn one_silent_task(quiet: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    std::thread::spawn(move || {
        while let Ok((mut sock, _)) = listener.accept() {
            let request = read_request(&mut sock);
            let reply = match &request {
                r if r.starts_with("POST") => accepted(),
                r if r.contains(quiet) => json_reply(PENDING),
                _ => json_reply(DONE),
            };
            let _ = sock.write_all(reply.as_bytes());
        }
    });
    url
}

pub(super) fn only(queue: JoinHandle<Vec<String>>) -> String {
    queue.join().expect("stub thread").remove(0)
}

/// Simulated minute 0. Fixed, so the reported stamps convert to known minutes.
pub(super) fn epoch() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z").expect("literal").with_timezone(&Utc)
}

pub(super) fn read_request(sock: &mut TcpStream) -> String {
    let mut buf = vec![0u8; 8192];
    let mut filled = 0;
    loop {
        let n = sock.read(&mut buf[filled..]).expect("read");
        assert!(n > 0, "the client closed before finishing its request");
        filled += n;
        let text = String::from_utf8_lossy(&buf[..filled]).into_owned();
        if complete(&text) {
            return text;
        }
    }
}

/// Headers plus exactly `Content-Length` bytes of body have arrived.
pub(super) fn complete(text: &str) -> bool {
    let Some((head, body)) = text.split_once("\r\n\r\n") else { return false };
    body.len() >= content_length(head)
}

pub(super) fn content_length(head: &str) -> usize {
    head.lines()
        .find(|l| l.to_ascii_lowercase().starts_with("content-length:"))
        .and_then(|l| l.split(':').nth(1))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

pub(super) fn facility(benches: usize, per_bench: usize) -> Graph {
    let p = Parameters { bpa_num: benches, ipb_num: per_bench, ..Default::default() };
    Graph::build(&p)
}

/// The hop is non-zero, so the origin is a different node — `from == node` would claim
/// 4.5 min of travel to where the dots already stood.
pub(super) fn op(node: usize) -> Operation {
    Operation {
        node, from: node + 1, transit: 4.5, duration: 30.0, earliest_start: 120.0,
        experiment: 0, measuring: false,
    }
}

/// Every task the request carried, deserialized as the QUEUE's `TaskAssignment` — the type
/// `/tasks/submit/batch` takes an array of, and not the same-named push-path one (S-115).
/// Named for which of the two it is.
pub(super) fn batch_of(request: &str) -> Vec<QueuedTask> {
    let (_, body) = request.split_once("\r\n\r\n").expect("a body");
    serde_json::from_str(body)
        .unwrap_or_else(|e| panic!("body is not a list of queue TaskAssignments: {e}\n{body}"))
}

/// The first task of the batch, for a test whose subject is one submission's fields.
pub(super) fn body_of(request: &str) -> QueuedTask {
    batch_of(request).remove(0)
}

/// 130 ms and 160 ms past the epoch, i.e. simulated minutes 130 and 160 at
/// `--time-factor 1`.
pub(super) const PENDING: &str = r#"{"task_id":"wf-9-op1","workflow_id":"wf-9","status":"pending",
    "error":null,"started_at":null,"completed_at":null}"#;
pub(super) const RUNNING: &str = r#"{"task_id":"wf-9-op1","workflow_id":"wf-9","status":"running",
    "error":null,"started_at":"2026-01-01T00:00:00.130Z","completed_at":null}"#;
pub(super) const DONE: &str = r#"{"task_id":"wf-9-op1","workflow_id":"wf-9","status":"completed",
    "error":null,"started_at":"2026-01-01T00:00:00.130Z",
    "completed_at":"2026-01-01T00:00:00.160Z"}"#;
