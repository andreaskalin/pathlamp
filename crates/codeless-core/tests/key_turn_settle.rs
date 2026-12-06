//! A key's turn ends with the same after-steps as a command dispatched
//! over the socket: a follow-up whose job's result the turn collected
//! has run, and a results document the turn collected batches for has
//! grown, when `feed_key` (or `key_timeout`) returns. No test sleeps:
//! the job waker tells when the worker has reported, and a key bound to
//! a `job.*` command collects the report within the key's turn.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use codeless_core::Session;
use codeless_core::jobs::handle_job;
use codeless_keymap::{Key, parse};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn key(notation: &str) -> Key {
    parse(notation).unwrap()
}

fn bind(session: &mut Session, keys: &str, command: &str) {
    session
        .dispatch(
            "keys.bind",
            json!({"context": "document", "keys": keys, "command": command}),
        )
        .unwrap();
}

/// A throwaway directory, removed on drop.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-key-turn-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(fs::canonicalize(dir).unwrap())
    }

    fn write(&self, file: &str, content: &str) -> String {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path.to_string_lossy().into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A waker that reports each call: the worker has sent a report (a
/// progress or its outcome), which is in the channel and not yet
/// collected.
fn waker(session: &mut Session) -> Receiver<()> {
    let (woken, wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    wakes
}

fn job_of(handle: &Value) -> String {
    handle_job(handle)
        .unwrap_or_else(|| panic!("not a handle: {handle}"))
        .to_owned()
}

#[cfg(unix)]
mod follow_up {
    use std::os::unix::fs::PermissionsExt;

    use codeless_core::config_files::{ConfigSpec, load};

    use super::*;

    /// A session whose `user.x` prints `nav.goto` to line 3 of a
    /// document as its `commands` output, which a follow-up runs once
    /// the job's result is collected; the document's path.
    fn session(dir: &Dir) -> (Session, String) {
        let document: String = (1..=10).map(|n| format!("line {n}\n")).collect();
        let document = dir.write("a.md", &document);
        let program = dir.write(
            "x",
            &format!("#!/bin/sh\nprintf '%s\\n' \"nav.goto path='{document}' line=3\"\n"),
        );
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let config = dir.write(
            "config.toml",
            &format!("[commands.x]\nrun = \"{program}\"\nstdout = \"commands\"\n"),
        );
        let session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(PathBuf::from(config)),
                ..ConfigSpec::default()
            }),
        );
        assert_eq!(session.config_issues(), []);
        (session, document)
    }

    /// Starts `user.x` and waits until its worker has reported the
    /// outcome; nothing has collected it. Its job.
    fn finished_uncollected(session: &mut Session) -> String {
        let wakes = waker(session);
        let job = job_of(&session.dispatch("user.x", json!({})).unwrap());
        wakes
            .recv_timeout(TIMEOUT)
            .expect("the worker reports the outcome");
        assert_eq!(session.current_location(), None, "nothing ran yet");
        job
    }

    fn at(session: &Session) -> Option<(String, usize)> {
        session
            .current_location()
            .map(|location| (location.path.clone(), location.pos.line))
    }

    #[test]
    fn a_dispatched_command_that_collects_a_finished_job_has_its_follow_up_applied() {
        let dir = Dir::new("dispatch");
        let (mut session, document) = session(&dir);
        let job = finished_uncollected(&mut session);
        session.dispatch("job.status", json!({"job": job})).unwrap();
        assert_eq!(at(&session), Some((document, 3)));
    }

    #[test]
    fn a_key_whose_command_collects_a_finished_job_has_its_follow_up_applied_when_feed_key_returns()
    {
        let dir = Dir::new("key");
        let (mut session, document) = session(&dir);
        let job = finished_uncollected(&mut session);
        bind(&mut session, "x", &format!("job.status job={job}"));
        let fed = session.feed_key(key("x"));
        assert_eq!(fed.dispatched.len(), 1, "the key ran job.status");
        assert_eq!(
            at(&session),
            Some((document, 3)),
            "the follow-up ran before feed_key returned"
        );
    }

    #[test]
    fn a_pending_key_resolved_by_timeout_has_its_follow_up_applied_when_key_timeout_returns() {
        let dir = Dir::new("timeout");
        let (mut session, document) = session(&dir);
        let job = finished_uncollected(&mut session);
        bind(&mut session, "z", &format!("job.status job={job}"));
        bind(&mut session, "z z", "rpc.ping");
        assert!(session.feed_key(key("z")).dispatched.is_empty());
        let ran = session.key_timeout();
        assert_eq!(ran.len(), 1, "the timeout ran job.status");
        assert_eq!(
            at(&session),
            Some((document, 3)),
            "the follow-up ran before key_timeout returned"
        );
    }
}

mod grow {
    use super::*;

    /// Starts a `search.tree` for `fn main` in a small project, and
    /// waits until its worker has reported a first batch of matches;
    /// nothing has collected it, and the results document is empty.
    /// The empty document's revision.
    fn reported_uncollected(session: &mut Session, project: &Dir) -> u64 {
        project.write("crates/a/main.rs", "// a\nfn main() {}\n");
        project.write("crates/b/main.rs", "fn main() {\n    b();\n}\n");
        let wakes = waker(session);
        let handle = session
            .dispatch(
                "search.tree",
                json!({"pattern": "fn main", "path": project.0.join("crates")}),
            )
            .unwrap();
        job_of(&handle);
        wakes
            .recv_timeout(TIMEOUT)
            .expect("the worker reports a batch");
        let document = session.current_document().expect("the results document");
        assert_eq!(document.path, "results:search.tree");
        assert!(document.blocks.is_empty(), "nothing collected yet");
        document.revision
    }

    #[test]
    fn a_dispatched_command_that_collects_search_batches_shows_the_grown_document() {
        let project = Dir::new("grow-dispatch");
        let mut session = Session::new();
        let before = reported_uncollected(&mut session, &project);
        session.dispatch("job.list", json!({})).unwrap();
        let document = session.current_document().unwrap();
        assert!(!document.blocks.is_empty(), "the document grew");
        assert!(document.revision > before);
    }

    #[test]
    fn a_key_whose_command_collects_search_batches_shows_the_grown_document_when_feed_key_returns()
    {
        let project = Dir::new("grow-key");
        let mut session = Session::new();
        let before = reported_uncollected(&mut session, &project);
        bind(&mut session, "x", "job.list");
        let fed = session.feed_key(key("x"));
        assert_eq!(fed.dispatched.len(), 1, "the key ran job.list");
        let document = session.current_document().unwrap();
        assert!(
            !document.blocks.is_empty(),
            "the document grew before feed_key returned"
        );
        assert!(document.revision > before);
    }
}
