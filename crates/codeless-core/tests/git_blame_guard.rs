//! A line of a blame document longer than `source.long_line_threshold`
//! bytes is given no tokens; a line of exactly that length is.

#![cfg(unix)]

mod git_support;

use std::time::Duration;

use codeless_core::Session;
use git_support::Repo;
use serde_json::json;

const TIMEOUT: Duration = Duration::from_secs(20);

#[test]
fn a_line_of_exactly_the_threshold_is_highlighted_and_a_longer_one_is_not() {
    let mut repo = Repo::new("blame-guard");
    // 10 bytes, 11 bytes and 10 bytes again, each with a keyword.
    repo.write("a.js", b"var a = 1;\nvar bb = 1;\nvar c = 1;\n");
    repo.commit("Add a.js");
    let file = repo.path("a.js");
    let id = format!("git:blame:{file}");

    let mut session = Session::new();
    session
        .dispatch(
            "config.set",
            json!({"name": "source.long_line_threshold", "value": 10}),
        )
        .unwrap();
    let handle = session
        .dispatch("git.blame", json!({"path": file}))
        .unwrap();
    session
        .wait_job(handle["job"].as_str().unwrap(), Some(TIMEOUT))
        .unwrap();
    let events = session.registry().bus().subscribe("doc.progressed");
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, Some(TIMEOUT)).unwrap();

    let keywords: Vec<usize> = events
        .try_iter()
        .filter(|e| e.name == "doc.progressed")
        .map(|e| e.data["progress"].clone())
        .filter(|chunk| chunk["path"] == id)
        .flat_map(|chunk| chunk["tokens"].as_array().cloned().unwrap_or_default())
        .filter(|t| t["class"] == "token.keyword")
        .map(|t| t["start"].as_u64().unwrap() as usize)
        .collect();

    let document = session.current_document().unwrap().into_owned();
    assert_eq!(document.path, id);
    let code_start = |line: usize| {
        document.blocks[line]
            .spans
            .last()
            .unwrap()
            .source
            .start
            .offset
    };
    assert!(keywords.contains(&code_start(0)), "10 bytes: {keywords:?}");
    assert!(
        !keywords.contains(&code_start(1)),
        "11 bytes is guarded: {keywords:?}"
    );
    assert!(keywords.contains(&code_start(2)), "10 bytes: {keywords:?}");
}
