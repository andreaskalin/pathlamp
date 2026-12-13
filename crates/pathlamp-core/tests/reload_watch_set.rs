//! Every file document in the open set is watched while a poster is
//! set, however it got there: not only by `doc.open`.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use pathlamp_core::Session;
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_millis(700);

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A session with a poster, `a.md` (linking to `b.md`) opened; the
/// paths of both.
fn linked(name: &str) -> (tempfile::TempDir, Session, String, String, Receiver<String>) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-reload-set-{name}-"))
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.md"), dir.join("b.md"));
    fs::write(&a, "# A\n\n[to b](b.md)\n").unwrap();
    fs::write(&b, "# B\n").unwrap();
    let path = |p: &PathBuf| p.to_str().unwrap().to_owned();
    let (tx, rx) = mpsc::channel();
    let mut session = Session::new();
    session.set_change_poster(move |changed| {
        let _ = tx.send(changed);
    });
    call(&mut session, "doc.open", json!({"path": path(&a)}));
    (temp, session, path(&a), path(&b), rx)
}

#[test]
fn a_document_entered_by_following_a_link_is_watched() {
    let (_dir, mut session, _a, b, rx) = linked("follow");
    call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(
        call(&mut session, "session.info", json!({}))["current"],
        b.as_str()
    );
    fs::write(&b, "# B\n\nchanged\n").unwrap();
    assert_eq!(rx.recv_timeout(WAIT).expect("b.md was posted"), b);
}

#[test]
fn a_document_that_leaves_the_open_set_is_unwatched() {
    let (_dir, mut session, _a, b, rx) = linked("leave");
    call(&mut session, "nav.follow", json!({"link": "l1"}));
    call(&mut session, "doc.close", json!({"path": b}));
    fs::write(&b, "# B\n\nafter the close\n").unwrap();
    if let Ok(path) = rx.recv_timeout(SETTLE) {
        panic!("unexpected post of {path}");
    }
}
