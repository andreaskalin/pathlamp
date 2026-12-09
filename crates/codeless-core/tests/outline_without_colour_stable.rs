//! A document with no rule file or no language is not highlighted for
//! its outline: no job, and an answer that is complete at once.

use codeless_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn no_job_and_complete_at_once(path: &str) {
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    assert_eq!(
        call(&mut session, "doc.outline", json!({})),
        json!({"headings": [], "complete": true})
    );
    assert_eq!(
        call(&mut session, "sym.outline", json!({})),
        json!({"symbols": [], "source": "none", "complete": true})
    );
    let jobs = call(&mut session, "job.list", json!({}));
    assert_eq!(jobs["jobs"], json!([]), "no job was started");
}

#[test]
fn a_kotlin_file_starts_no_job_and_its_outline_is_complete_at_once() {
    let path = format!(
        "{}/../../fixtures/code/hello.kt",
        env!("CARGO_MANIFEST_DIR")
    );
    no_job_and_complete_at_once(&std::fs::canonicalize(path).unwrap().to_string_lossy());
}

#[test]
fn a_file_with_no_language_starts_no_job_and_its_outline_is_complete_at_once() {
    let temp = tempfile::Builder::new()
        .prefix("codeless-owc-")
        .tempdir()
        .unwrap();
    let dir = temp.path().to_owned();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("data.frobnicate");
    std::fs::write(&path, "fn main() {}\n").unwrap();
    no_job_and_complete_at_once(&std::fs::canonicalize(path).unwrap().to_string_lossy());
}
