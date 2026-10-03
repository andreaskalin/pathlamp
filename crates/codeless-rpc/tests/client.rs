//! The client side: discovery, session listing, calls and batches,
//! against servers with a stub sink.

use std::fs;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;

use codeless_platform::ipc;
use codeless_rpc::client::{
    Client, DiscoverError, Selection, discover, list_sessions, session_list_result,
};
use codeless_rpc::{Server, socket_path_in};
use serde_json::{Value, json};

/// A fresh directory, short enough for socket paths.
fn dir(name: &str) -> PathBuf {
    let dir = PathBuf::from("/tmp").join(format!("cl-cli-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    dir
}

/// Answers a request with its method as the result; no answer to a
/// notification.
fn stub(line: String, reply: Sender<String>) -> bool {
    let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
    if let Some(id) = request.get("id") {
        let response = json!({"jsonrpc": "2.0", "id": id, "result": {"method": request["method"]}});
        let _ = reply.send(response.to_string());
    }
    true
}

fn serve(dir: &Path, name: &str) -> Server {
    Server::bind(&socket_path_in(dir, name).unwrap(), stub).unwrap()
}

#[test]
fn listing_names_the_running_sessions_sorted_and_skips_stale_sockets() {
    let dir = dir("list");
    let _b = serve(&dir, "b");
    let _a = serve(&dir, "a");
    fs::write(dir.join("notes.txt"), "").unwrap();
    // A socket file nobody listens at.
    let killed = ipc::Listener::bind(&dir.join("killed.sock")).unwrap();
    fs::hard_link(killed.path(), dir.join("stale.sock")).unwrap();
    drop(killed);
    let names: Vec<_> = list_sessions(&dir).into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["a", "b"]);
    let result = session_list_result(&dir);
    assert_eq!(result["sessions"][0]["name"], "a");
    assert_eq!(result["sessions"].as_array().unwrap().len(), 2);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn discovery_prefers_socket_then_session_then_env_then_the_only_session() {
    let dir = dir("order");
    let only = serve(&dir, "only");
    let all = Selection {
        socket: Some("/s".into()),
        session: Some("x".into()),
        env_socket: Some("/e".into()),
    };
    assert_eq!(discover(&dir, &all).unwrap(), Path::new("/s"));
    let no_socket = Selection {
        socket: None,
        ..all.clone()
    };
    assert_eq!(discover(&dir, &no_socket).unwrap(), dir.join("x.sock"));
    let env_only = Selection {
        session: None,
        ..no_socket
    };
    assert_eq!(discover(&dir, &env_only).unwrap(), Path::new("/e"));
    assert_eq!(discover(&dir, &Selection::default()).unwrap(), only.path());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn discovery_fails_with_no_session_and_lists_several() {
    let dir = dir("fail");
    assert!(matches!(
        discover(&dir, &Selection::default()),
        Err(DiscoverError::NoSession)
    ));
    let _a = serve(&dir, "a");
    let _b = serve(&dir, "b");
    let error = discover(&dir, &Selection::default()).unwrap_err();
    assert!(matches!(&error, DiscoverError::Several(names) if names == &["a", "b"]));
    assert!(error.to_string().contains("a, b"), "{error}");
    let bad = Selection {
        session: Some("../x".into()),
        ..Selection::default()
    };
    assert!(matches!(discover(&dir, &bad), Err(DiscoverError::Name(_))));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_call_returns_the_result_matched_by_id() {
    let dir = dir("call");
    let server = serve(&dir, "t1");
    let mut client = Client::connect(server.path()).unwrap();
    assert_eq!(
        client.call("a.b", json!({})).unwrap().unwrap(),
        json!({"method": "a.b"})
    );
    assert_eq!(
        client.call("c.d", json!({})).unwrap().unwrap(),
        json!({"method": "c.d"})
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_call_skips_notifications_and_returns_an_error_object() {
    let dir = dir("err");
    let path = dir.join("t1.sock");
    let listener = ipc::Listener::bind(&path).unwrap();
    let fake = thread::spawn(move || {
        let mut stream = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(stream.try_clone().unwrap())
            .read_line(&mut line)
            .unwrap();
        let id = serde_json::from_str::<Value>(&line).unwrap()["id"].clone();
        let notification = json!({"jsonrpc": "2.0", "method": "event", "params": {}});
        let error = json!({"jsonrpc": "2.0", "id": id, "error": {"code": 1006, "message": "m"}});
        writeln!(stream, "{notification}\n{error}").unwrap();
    });
    let mut client = Client::connect(&path).unwrap();
    let error = client.call("x.y", json!({})).unwrap().unwrap_err();
    assert_eq!(error["code"], 1006);
    fake.join().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn connecting_to_a_missing_socket_fails() {
    let dir = dir("none");
    assert!(Client::connect(&dir.join("nope.sock")).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_batch_writes_one_response_per_request_and_none_for_notifications() {
    let dir = dir("batch");
    let server = serve(&dir, "t1");
    let mut client = Client::connect(server.path()).unwrap();
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":7,"method":"rpc.ping"}"#,
        "\n\n",
        r#"{"jsonrpc":"2.0","method":"note.only"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":"s","method":"rpc.ping"}"#,
        "\n",
    );
    let mut lines: Vec<Value> = Vec::new();
    let output = |line: &str| {
        lines.push(serde_json::from_str(line).unwrap());
        Ok(())
    };
    client.batch(Cursor::new(input), output).unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["id"], 7);
    assert_eq!(lines[1]["id"], "s");
    fs::remove_dir_all(&dir).unwrap();
}
