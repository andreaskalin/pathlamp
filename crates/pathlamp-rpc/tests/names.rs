//! A server's name: the first free of `NAME`, `NAME-2`, …, and renaming
//! a running server.
//!
//! In a test binary of its own, starting no process: a forked child
//! holds every listening socket open until it execs.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Barrier};
use std::thread;

use pathlamp_platform::ipc::Stream;
use pathlamp_rpc::{Error, Server, socket_path_in};
use serde_json::{Value, json};

fn dir(name: &str) -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("cl-nam-{name}-"))
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
    (handle, dir)
}

/// Answers a request with its method as the result.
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

/// One call on an open connection; the method the stub echoes.
fn call(stream: &mut Stream, method: &str) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method});
    writeln!(stream, "{request}").unwrap();
    stream.flush().unwrap();
    let mut line = String::new();
    BufReader::new(stream.try_clone().unwrap())
        .read_line(&mut line)
        .unwrap();
    serde_json::from_str::<Value>(&line).unwrap()["result"]["method"].clone()
}

#[test]
fn the_base_name_is_bound_when_free() {
    let (_tmp, dir) = dir("free");
    let server = Server::bind_free(&dir, "proj", stub, None).unwrap();
    assert_eq!(server.name(), "proj");
    assert_eq!(server.path(), dir.join("proj.sock"));
}

#[test]
fn a_taken_name_goes_on_to_the_first_free_suffix() {
    let (_tmp, dir) = dir("next");
    let _a = serve(&dir, "proj");
    let _c = serve(&dir, "proj-3");
    let second = Server::bind_free(&dir, "proj", stub, None).unwrap();
    assert_eq!(second.name(), "proj-2");
    let fourth = Server::bind_free(&dir, "proj", stub, None).unwrap();
    assert_eq!(fourth.name(), "proj-4");
}

#[test]
fn a_freed_name_is_used_again() {
    let (_tmp, dir) = dir("again");
    let first = Server::bind_free(&dir, "proj", stub, None).unwrap();
    let second = Server::bind_free(&dir, "proj", stub, None).unwrap();
    assert_eq!(second.name(), "proj-2");
    drop(first);
    let third = Server::bind_free(&dir, "proj", stub, None).unwrap();
    assert_eq!(third.name(), "proj");
}

#[cfg(unix)]
#[test]
fn a_stale_socket_under_the_name_is_replaced() {
    let (_tmp, dir) = dir("stale");
    drop(std::os::unix::net::UnixListener::bind(dir.join("proj.sock")).unwrap());
    let server = Server::bind_free(&dir, "proj", stub, None).unwrap();
    assert_eq!(server.name(), "proj");
}

#[test]
fn after_proj_99_the_process_id_is_the_name() {
    let (_tmp, dir) = dir("full");
    let mut held = vec![serve(&dir, "p")];
    for n in 2..=99 {
        held.push(serve(&dir, &format!("p-{n}")));
    }
    let server = Server::bind_free(&dir, "p", stub, None).unwrap();
    assert_eq!(server.name(), std::process::id().to_string());
}

#[test]
fn a_name_too_long_for_a_socket_falls_back_to_the_process_id() {
    let (_tmp, dir) = dir("long");
    let base = "n".repeat(200);
    let server = Server::bind_free(&dir, &base, stub, None).unwrap();
    assert_eq!(server.name(), std::process::id().to_string());
}

#[test]
fn twenty_servers_starting_at_once_get_twenty_names() {
    let (_tmp, dir) = dir("many");
    let barrier = Arc::new(Barrier::new(20));
    let starters: Vec<_> = (0..20)
        .map(|_| {
            let barrier = Arc::clone(&barrier);
            let dir = dir.clone();
            thread::spawn(move || {
                barrier.wait();
                Server::bind_free(&dir, "proj", stub, None).unwrap()
            })
        })
        .collect();
    let servers: Vec<Server> = starters.into_iter().map(|t| t.join().unwrap()).collect();
    let mut names: Vec<String> = servers.iter().map(Server::name).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 20, "{names:?}");
    assert!(names.contains(&"proj".to_owned()));
    assert!(names.contains(&"proj-20".to_owned()));
}

#[test]
fn a_renamed_server_answers_under_the_new_name_on_old_and_new_connections() {
    let (_tmp, dir) = dir("rename");
    let server = serve(&dir, "old");
    let mut before = Stream::connect(&dir.join("old.sock")).unwrap();
    assert_eq!(call(&mut before, "a.b"), "a.b");
    let path = server.handle().rename("new").unwrap();
    assert_eq!(path, dir.join("new.sock"));
    assert_eq!(server.path(), path);
    assert_eq!(server.handle().path(), path);
    assert_eq!(server.name(), "new");
    assert!(!dir.join("old.sock").exists());
    assert_eq!(call(&mut before, "c.d"), "c.d");
    let mut after = Stream::connect(&path).unwrap();
    assert_eq!(call(&mut after, "e.f"), "e.f");
    drop(server);
    assert!(!path.exists());
}

#[test]
fn renaming_to_the_own_name_changes_nothing() {
    let (_tmp, dir) = dir("own");
    let server = serve(&dir, "same");
    assert_eq!(
        server.handle().rename("same").unwrap(),
        dir.join("same.sock")
    );
    assert_eq!(server.name(), "same");
}

#[test]
fn renaming_to_a_running_session_is_already_running_and_changes_neither() {
    let (_tmp, dir) = dir("taken");
    let server = serve(&dir, "mine");
    let _other = serve(&dir, "theirs");
    let error = server.handle().rename("theirs").err().unwrap();
    assert!(matches!(error, Error::AlreadyRunning { .. }), "{error}");
    assert_eq!(server.name(), "mine");
    Stream::connect(&dir.join("mine.sock")).unwrap();
    Stream::connect(&dir.join("theirs.sock")).unwrap();
}

#[test]
fn a_name_that_is_not_a_plain_file_name_is_refused() {
    let (_tmp, dir) = dir("bad");
    let server = serve(&dir, "mine");
    for name in ["", "..", ".", "a/b"] {
        let error = server.handle().rename(name).err().unwrap();
        assert!(
            matches!(error, Error::InvalidName { .. }),
            "{name:?}: {error}"
        );
    }
    let error = server.handle().rename(&"n".repeat(200)).err().unwrap();
    assert!(matches!(error, Error::PathTooLong { .. }), "{error}");
    assert_eq!(server.name(), "mine");
}

#[test]
fn remove_takes_the_file_under_its_new_name_and_leaves_one_bound_under_the_old() {
    let (_tmp, dir) = dir("rm");
    let server = serve(&dir, "old");
    let handle = server.handle();
    handle.rename("new").unwrap();
    let other = serve(&dir, "old");
    handle.remove();
    assert!(!dir.join("new.sock").exists());
    assert!(dir.join("old.sock").exists());
    drop(server);
    assert!(dir.join("old.sock").exists());
    drop(other);
    let left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name() != ".lock")
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn renaming_to_a_name_whose_socket_path_holds_another_file_is_taken() {
    let (_tmp, dir) = dir("stray");
    let server = serve(&dir, "mine");
    fs::write(dir.join("stray.sock"), "keep").unwrap();
    let error = server.handle().rename("stray").err().unwrap();
    assert!(matches!(error, Error::AlreadyRunning { .. }), "{error}");
    assert_eq!(fs::read_to_string(dir.join("stray.sock")).unwrap(), "keep");
    assert_eq!(server.name(), "mine");
}

// Mutation survivors of ext 3: the longest name that fits, and a
// directory that cannot hold a socket.

#[test]
fn a_rename_to_the_longest_path_a_socket_allows_works_and_one_more_does_not() {
    let (_tmp, dir) = dir("max");
    let server = serve(&dir, "mine");
    let limit = pathlamp_platform::ipc::max_path_len();
    let fixed = dir.join(".sock").as_os_str().len();
    let name = "n".repeat(limit - fixed);
    let exact = socket_path_in(&dir, &name).unwrap();
    assert_eq!(exact.as_os_str().len(), limit);

    assert_eq!(server.handle().rename(&name).unwrap(), exact);
    assert_eq!(server.name(), name);
    Stream::connect(&exact).unwrap();

    let longer = "n".repeat(limit - fixed + 1);
    let error = server.handle().rename(&longer).err().unwrap();
    assert!(matches!(error, Error::PathTooLong { .. }), "{error}");
    assert_eq!(server.name(), name);
}

#[test]
fn a_directory_that_does_not_exist_is_an_io_error_naming_the_first_path_not_a_fallback() {
    let (_tmp, dir) = dir("gone");
    let missing = dir.join("no-such-directory");
    let error = Server::bind_free(&missing, "proj", stub, None)
        .err()
        .unwrap();
    match error {
        Error::Io { path, .. } => assert_eq!(path, missing.join("proj.sock")),
        other => panic!("expected Io for the first name, got {other:?}"),
    }
}
