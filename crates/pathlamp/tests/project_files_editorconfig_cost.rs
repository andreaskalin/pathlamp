//! An `.editorconfig` made to cost much does not stop pathlamp when a
//! file beside it is opened. Story editorconfig-in-bounded-time; the
//! costs themselves are in the tests of pathlamp-fs.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::path::Path;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Size};
use project_files_common::{LIMIT, Project};
use serde_json::json;

/// Opening a file is to take this long at most, in a build without
/// optimisation and on a busy machine.
const SOON: Duration = Duration::from_secs(5);

/// Names of sections that a matcher which goes back, or which makes room
/// for each character, does not come to the end of.
fn hostile() -> [(&'static str, String); 4] {
    let nested = |count: usize| "{a,".repeat(count) + &"}".repeat(count);
    [
        ("alternatives", "{a,aa}".repeat(30)),
        ("the longest name", "{a,aa}".repeat(682)),
        ("wide classes", "[\u{2}-\u{10ffff}]".repeat(200)),
        ("nested braces", nested(30_000)),
    ]
}

/// A name that the patterns, with `.rs` after them, are for but for its
/// first character.
fn name() -> String {
    "b".to_owned() + &"a".repeat(200) + ".rs"
}

/// The project with that file and, beside it, an `.editorconfig` with a
/// section `pattern` between two for all files.
fn project(pattern: &str) -> Project {
    let project = Project::new();
    project.write(&format!("project/sub/{}", name()), "\tx\n");
    project.write(
        "project/sub/.editorconfig",
        &format!("root = true\n[*]\ntab_width = 7\n[{pattern}.rs]\ntab_width = 2\n"),
    );
    project
}

#[test]
fn a_file_is_opened_and_rendered_soon() {
    for (what, pattern) in hostile() {
        let project = project(&pattern);
        let file = project.root.join("sub").join(name());
        let began = Instant::now();
        let (answers, ended) = project.batch(&[("doc.open", json!({ "path": file }))]);
        assert!(began.elapsed() < SOON, "{what}: {:?}", began.elapsed());
        assert!(answers[0]["error"].is_null(), "{what}: {}", answers[0]);
        assert_eq!(ended.stderr, "", "{what}");

        let began = Instant::now();
        let ended = project.pathlamp(&["render", file.to_str().unwrap()], "");
        assert!(began.elapsed() < SOON, "{what}: {:?}", began.elapsed());
        assert_eq!(ended.code, Some(0), "{what}: {}", ended.stderr);
        assert_eq!(ended.stdout.find('x'), Some(7), "{what}");
    }
}

#[test]
fn the_viewer_shows_the_file_and_takes_keys() {
    let project = project(&"{a,aa}".repeat(30));
    let file = project.root.join("sub").join(name());
    // It may compute without end: a limit on its memory and its time.
    let limit = if cfg!(target_os = "linux") {
        "ulimit -c 0; ulimit -v 2000000; ulimit -t 20; "
    } else {
        ""
    };
    let viewer = Harness::spawn(
        Path::new("/bin/sh"),
        &[
            "-c",
            &format!("{limit}exec \"$@\""),
            "sh",
            env!("CARGO_BIN_EXE_pathlamp"),
            "--no-query",
            "--no-socket",
            file.to_str().unwrap(),
        ],
        Size { cols: 80, rows: 12 },
        Options {
            // The shell does not take the argument; the program has it.
            no_query: false,
            ..Options::default()
        },
    )
    .unwrap();
    let shown = viewer.wait_for(|screen| screen.contains("       x"), LIMIT);
    assert!(shown.is_ok(), "{:#?}", viewer.screen().rows());
    viewer.send_keys("q").unwrap();
    assert_eq!(viewer.wait_exit(LIMIT).unwrap().exit_code(), 0);
}
