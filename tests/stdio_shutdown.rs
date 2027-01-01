use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

struct Plugin(Child);

impl Plugin {
    fn spawn(stdout: Stdio) -> (Self, ChildStdin) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_trino-plugin"))
            .stdin(Stdio::piped())
            .stdout(stdout)
            .spawn()
            .expect("spawn plugin");
        let input = child.stdin.take().unwrap();
        (Self(child), input)
    }

    fn exit_within(&mut self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.0.try_wait().expect("poll plugin") {
                assert!(status.success(), "plugin exited with {status}");
                return;
            }
            assert!(
                Instant::now() < deadline,
                "plugin did not exit after stdin EOF"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Plugin {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn request(input: &mut ChildStdin, id: u32, method: &str, params: Value) {
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
    )
    .unwrap();
}

fn accept(listener: &TcpListener, timeout: Duration) -> TcpStream {
    let deadline = Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                return stream;
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                thread::sleep(Duration::from_millis(5));
            }
            Err(err) => panic!("expected loopback request: {err}"),
        }
    }
}

fn read_request(mut stream: &TcpStream) -> String {
    let mut lines = BufReader::new(&mut stream);
    let mut first = String::new();
    lines.read_line(&mut first).unwrap();
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
            break;
        }
    }
    first
}

fn reply(stream: &mut TcpStream, status: &str, body: &str) {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
}

fn coordinator() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let host = format!("http://{}", listener.local_addr().unwrap());
    (listener, host)
}

#[test]
fn idle_eof_exits_immediately() {
    let (mut plugin, input) = Plugin::spawn(Stdio::null());
    drop(input);
    plugin.exit_within(Duration::from_secs(1));
}

#[test]
fn eof_releases_query_even_when_result_get_is_stalled() {
    assert_bounded_query_eof(false);
}

#[test]
fn eof_does_not_wait_indefinitely_for_delete() {
    assert_bounded_query_eof(true);
}

fn stall_query_result(input: &mut ChildStdin, listener: &TcpListener, host: &str) -> TcpStream {
    request(
        input,
        1,
        "execute_query",
        json!({"query":"SELECT 1","params":{"host":host}}),
    );
    let mut submit = accept(listener, Duration::from_secs(3));
    assert!(read_request(&submit).starts_with("POST /v1/statement "));
    let page =
        json!({"id":"q1","nextUri":format!("{host}/v1/statement/q/1"),"stats":{"state":"RUNNING"}});
    reply(&mut submit, "200 OK", &page.to_string());
    drop(submit);
    let stalled = accept(listener, Duration::from_secs(3));
    assert!(read_request(&stalled).starts_with("GET /v1/statement/q/1 "));
    stalled
}

fn assert_bounded_query_eof(stall_delete: bool) {
    let (listener, host) = coordinator();
    let (mut plugin, mut input) = Plugin::spawn(Stdio::null());
    let _stalled = stall_query_result(&mut input, &listener, &host);
    drop(input);
    let mut cancel = accept(&listener, Duration::from_secs(3));
    assert!(read_request(&cancel).starts_with("DELETE /v1/statement/q/1 "));
    if !stall_delete {
        reply(&mut cancel, "204 No Content", "");
    }
    plugin.exit_within(Duration::from_secs(3));
}

fn start_pending_worker(
    input: &mut ChildStdin,
    listener: &TcpListener,
    host: &str,
    path: &str,
    id: Option<Value>,
) -> TcpStream {
    let timeout = Duration::from_secs(5);
    let mut message = json!({"jsonrpc":"2.0", "method":"execute_query",
        "params":{"params":{"host":host}, "query":"SELECT 1"}});
    if let Some(id) = id {
        message["id"] = id;
    }
    writeln!(input, "{message}").unwrap();
    let mut post = accept(listener, timeout);
    assert!(read_request(&post).starts_with("POST /v1/statement "));
    reply(
        &mut post,
        "200 OK",
        &json!({"id": path, "nextUri": path}).to_string(),
    );
    let page = accept(listener, timeout);
    assert!(read_request(&page).starts_with(&format!("GET {path} ")));
    page
}

#[test]
fn eof_cleans_up_both_overlapping_query_notifications() {
    let (listener, host) = coordinator();
    let (mut plugin, mut input) = Plugin::spawn(Stdio::piped());
    let _a = start_pending_worker(&mut input, &listener, &host, "/a", None);
    let _b = start_pending_worker(&mut input, &listener, &host, "/b", None);
    drop(input);
    let mut paths = Vec::new();
    for _ in 0..2 {
        let mut delete = accept(&listener, Duration::from_secs(5));
        let line = read_request(&delete);
        assert!(line.starts_with("DELETE "));
        paths.push(line.split_whitespace().nth(1).unwrap().to_owned());
        reply(&mut delete, "204 No Content", "");
    }
    paths.sort();
    assert_eq!(paths, ["/a", "/b"]);
    plugin.exit_within(Duration::from_secs(3));
    assert!(BufReader::new(plugin.0.stdout.take().unwrap())
        .lines()
        .next()
        .is_none());
}

#[test]
fn completed_notifications_do_not_block_dispatch_or_replace_a_null_id() {
    let (listener, host) = coordinator();
    let (mut plugin, mut input) = Plugin::spawn(Stdio::piped());
    let mut a = start_pending_worker(&mut input, &listener, &host, "/a", None);
    let _b = start_pending_worker(&mut input, &listener, &host, "/b", Some(Value::Null));
    let mut c = start_pending_worker(&mut input, &listener, &host, "/c", None);
    let stdout = plugin.0.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            tx.send(serde_json::from_str::<Value>(&line.unwrap()).unwrap())
                .unwrap();
        }
    });
    // Finish the third and first workers out of order while the middle one
    // stays blocked. Neither notification may answer or own the null ID.
    reply(&mut c, "200 OK", r#"{"id":"/c","data":[[1]]}"#);
    reply(&mut a, "200 OK", r#"{"id":"/a","data":[[1]]}"#);
    drop((a, c));
    let timeout = Duration::from_secs(3);
    for id in 10..15 {
        request(&mut input, id, "ping", Value::Null);
        assert_eq!(rx.recv_timeout(timeout).unwrap()["id"], id);
        thread::sleep(Duration::from_millis(25));
    }
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","method":"cancel","params":{"id":null}})
    )
    .unwrap();
    let mut delete = accept(&listener, timeout);
    assert!(read_request(&delete).starts_with("DELETE /b "));
    reply(&mut delete, "204 No Content", "");
    let cancelled = rx.recv_timeout(timeout).unwrap();
    assert_eq!(cancelled.get("id"), Some(&Value::Null));
    assert_eq!(cancelled["error"]["code"], -32800);
    drop(input);
    plugin.exit_within(timeout);
    reader.join().unwrap();
    assert!(rx.try_recv().is_err());
}

#[test]
fn eof_is_bounded_while_metadata_is_stalled_and_work_is_queued() {
    let (listener, host) = coordinator();
    let (mut plugin, mut input) = Plugin::spawn(Stdio::null());
    let params = json!({"params":{"host":host}});
    request(&mut input, 1, "get_databases", params.clone());
    let stalled = accept(&listener, Duration::from_secs(3));
    assert!(read_request(&stalled).starts_with("POST /v1/statement "));
    request(&mut input, 2, "get_databases", params);
    drop(input);
    plugin.exit_within(Duration::from_secs(3));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    drop(stalled);
}

#[test]
fn eof_discards_queued_metadata_after_the_in_flight_request_finishes() {
    let (listener, host) = coordinator();
    let (queued_listener, queued_host) = coordinator();
    let (mut plugin, mut input) = Plugin::spawn(Stdio::piped());
    let _stalled_get = stall_query_result(&mut input, &listener, &host);
    request(
        &mut input,
        2,
        "get_databases",
        json!({"params":{"host":host}}),
    );
    let mut metadata = accept(&listener, Duration::from_secs(3));
    assert!(read_request(&metadata).starts_with("POST /v1/statement "));
    request(
        &mut input,
        3,
        "get_databases",
        json!({"params":{"host":queued_host}}),
    );
    drop(input);

    // The EOF-triggered DELETE proves shutdown has started. Leave it unanswered
    // so the metadata worker can finish its current request during the grace period.
    let cancel = accept(&listener, Duration::from_secs(3));
    assert!(read_request(&cancel).starts_with("DELETE /v1/statement/q/1 "));
    reply(
        &mut metadata,
        "200 OK",
        &json!({"columns":[{"name":"Catalog","type":"varchar"}],"data":[["memory"]]}).to_string(),
    );
    drop(metadata);

    plugin.exit_within(Duration::from_secs(3));
    let stdout = plugin.0.stdout.take().unwrap();
    let line = BufReader::new(stdout)
        .lines()
        .next()
        .expect("in-flight metadata response")
        .unwrap();
    let response: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response["id"], json!(2));
    assert_eq!(response["result"], json!(["memory"]));
    match queued_listener.accept() {
        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {}
        other => panic!("queued metadata reached the coordinator after EOF: {other:?}"),
    }
}
