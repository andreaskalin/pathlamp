//! The settings files above a document share the time that a command has
//! for the document itself (story leased-document-in-time): several
//! documents under an `.editorconfig` whose lease is kept are read, and
//! the command waits for it once. Linux only.
#![cfg(target_os = "linux")]

#[path = "../../../test-support/lease.rs"]
mod lease;

use std::fs;
use std::time::Duration;

use lease::Lease;
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::json;

/// How long the lease is kept.
const KEPT: Duration = Duration::from_secs(6);
/// A command ends this long after it has first asked for the file.
const MOST: Duration = Duration::from_secs(3);

/// `attempt` says how long it took: the fastest of some counts, as a busy
/// machine only adds time.
#[track_caller]
fn in_time(mut attempt: impl FnMut() -> Duration) {
    let took: Vec<Duration> = (0..3).map(|_| attempt()).collect();
    assert!(took.iter().any(|took| *took <= MOST), "{took:?}");
}

#[test]
fn one_command_waits_once_for_the_settings_of_the_documents_that_it_reads() {
    in_time(|| {
        let temp = tempfile::Builder::new().prefix("pl-ls-").tempdir().unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        let mut text = String::new();
        for name in ["a.md", "b.md", "c.md"] {
            fs::write(root.join(name), "# Head\n").unwrap();
            text += &format!("[{name}]({name}#head) [{name}]({name}#gone)\n");
        }
        fs::write(root.join("main.md"), text).unwrap();
        fs::write(root.join(".editorconfig"), "[*]\ntab_width = 3\n").unwrap();
        let mut session = Session::new();
        let main = json!({ "path": root.join("main.md") });
        session.dispatch("doc.open", main).unwrap();
        let lease = Lease::given_back(&root.join(".editorconfig"), KEPT);
        let links = session.dispatch("doc.links", json!({"check": true}));
        let took = lease.asked_at().expect("nobody opened it").elapsed();
        let links = links.unwrap();
        let broken = links["links"].as_array().unwrap().iter();
        let broken: Vec<bool> = broken.map(|link| link["broken"] == true).collect();
        assert_eq!(broken, [false, true, false, true, false, true], "{links}");
        took
    });
}

/// In a job, whose worker is another thread than that of the command.
#[test]
fn a_job_has_one_time_for_a_document_and_its_settings() {
    in_time(|| {
        let temp = tempfile::Builder::new().prefix("pl-ls-").tempdir().unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        fs::write(root.join("a.md"), "# Head\n").unwrap();
        fs::write(root.join(".editorconfig"), "[*]\ntab_width = 3\n").unwrap();
        let late = Lease::given_back(&root.join("a.md"), Duration::from_millis(1500));
        let _kept = Lease::given_back(&root.join(".editorconfig"), KEPT);
        let mut session = Session::new();
        let path = json!({ "path": root.join("a.md") });
        let handle = session.dispatch("git.blame", path).unwrap();
        let job = handle_job(&handle).unwrap().to_owned();
        let ended = session.wait_job(&job, Some(KEPT * 3));
        let took = late.asked_at().expect("nobody opened it").elapsed();
        // The document was read; there is no repository.
        assert_ne!(ended.unwrap_err().kind(), "doc.unreadable");
        took
    });
}
