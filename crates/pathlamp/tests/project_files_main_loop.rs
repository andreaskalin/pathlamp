//! `search.tree` looks for the ignored directory of the document that is
//! read, which reads ignore files: the job does it, so that they hold
//! nothing but the job. Shown by a file whose lease is kept, for which
//! reading waits two seconds. Linux only. Story
//! tags-and-ignores-in-bounds.
#![cfg(target_os = "linux")]

#[path = "../../../test-support/lease.rs"]
mod lease;

use std::fs;
use std::time::{Duration, Instant};

use lease::Lease;
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::json;

/// Far less than the two seconds, and far more than a job takes to start.
const SOON: Duration = Duration::from_secs(1);

#[test]
fn a_search_from_a_document_gives_its_handle_before_an_ignore_file_is_read() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-main-loop-")
        .tempdir()
        .unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join(".gitignore"), "nothing\n").unwrap();
    fs::write(root.join("sub/a.md"), "needle\n").unwrap();
    let mut session = Session::new();
    let document = root.join("sub/a.md");
    session
        .dispatch("doc.open", json!({ "path": document }))
        .unwrap();
    let lease = Lease::on(&root.join(".gitignore"), false);
    // The fastest of some: a busy machine only adds time.
    let mut fastest = Duration::MAX;
    for _ in 0..3 {
        let began = Instant::now();
        let handle = session
            .dispatch("search.tree", json!({"pattern": "needle"}))
            .unwrap();
        fastest = fastest.min(began.elapsed());
        let job = handle_job(&handle).unwrap().to_owned();
        let result = session
            .wait_job(&job, Some(Duration::from_secs(60)))
            .unwrap();
        assert_eq!(result["files"][0]["path"], "sub/a.md");
        // From the list of results, back to the document.
        session
            .dispatch("doc.open", json!({ "path": document }))
            .unwrap();
    }
    lease.assert_was_asked_back();
    assert!(fastest < SOON, "the handle came after {fastest:?}");
}
