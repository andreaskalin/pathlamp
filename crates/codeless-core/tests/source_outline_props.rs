//! Property test of the symbols an open document's highlighting job
//! stores: for any fixture, at any length and from any viewport, they
//! are those `sym.outline path=` extracts from the same file in one
//! pass, whatever order the job's chunks were highlighted in.

use codeless_core::Session;
use codeless_highlight::CHECKPOINT_INTERVAL;
use proptest::prelude::*;
use serde_json::{Value, json};

/// The fixtures of `fixtures/code/` with a rule file, by file name.
const FIXTURES: [(&str, &str); 12] = [
    (
        "symbols.rs",
        include_str!("../../../fixtures/code/symbols.rs"),
    ),
    (
        "symbols.py",
        include_str!("../../../fixtures/code/symbols.py"),
    ),
    (
        "symbols.ts",
        include_str!("../../../fixtures/code/symbols.ts"),
    ),
    (
        "symbols.js",
        include_str!("../../../fixtures/code/symbols.js"),
    ),
    (
        "symbols.go",
        include_str!("../../../fixtures/code/symbols.go"),
    ),
    (
        "symbols.c",
        include_str!("../../../fixtures/code/symbols.c"),
    ),
    (
        "symbols.cpp",
        include_str!("../../../fixtures/code/symbols.cpp"),
    ),
    (
        "symbols.java",
        include_str!("../../../fixtures/code/symbols.java"),
    ),
    (
        "symbols.cs",
        include_str!("../../../fixtures/code/symbols.cs"),
    ),
    (
        "symbols.jl",
        include_str!("../../../fixtures/code/symbols.jl"),
    ),
    (
        "symbols.sh",
        include_str!("../../../fixtures/code/symbols.sh"),
    ),
    (
        "symbols.toml",
        include_str!("../../../fixtures/code/symbols.toml"),
    ),
];

/// The longest file of a case, in lines: four chunks of the job.
const MAX_LINES: usize = 3 * CHECKPOINT_INTERVAL + 100;

fn write(name: &str, content: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("codeless-source-outline-props-")
        .tempdir()
        .unwrap();
    let path = temp.path().join(name);
    std::fs::write(&path, content).unwrap();
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    (temp, path)
}

/// A fixture written out end to end as often as it takes to reach
/// `lines` lines, so that the job has several chunks to order: its
/// path and how many lines it has.
fn repeated(fixture: usize, lines: usize) -> (tempfile::TempDir, String, usize) {
    let (name, text) = FIXTURES[fixture];
    let times = lines.div_ceil(text.lines().count());
    let content = text.repeat(times);
    let (dir, path) = write(&format!("{times}-{name}"), &content);
    (dir, path, content.lines().count())
}

/// What `sym.outline` says of the open document at `path` once its
/// highlighting job, started from `viewport`, has finished.
fn stored(path: &str, viewport: Option<std::ops::Range<usize>>) -> Value {
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let handle = session.highlight(None, viewport).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    session.dispatch("sym.outline", json!({})).unwrap()
}

/// What `sym.outline path=` extracts from the file at `path`, which no
/// session has open.
fn cold(path: &str) -> Value {
    Session::new()
        .dispatch("sym.outline", json!({ "path": path }))
        .unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn the_symbols_a_job_stores_are_those_a_cold_extraction_finds(
        fixture in 0..FIXTURES.len(),
        lines in 1..=MAX_LINES,
        viewport in prop::option::of((any::<prop::sample::Index>(), 1..200usize)),
    ) {
        let (_dir, path, line_count) = repeated(fixture, lines);
        let viewport = viewport.map(|(first, height)| {
            let first = first.index(line_count) + 1;
            first..first + height
        });
        let stored = stored(&path, viewport.clone());
        prop_assert_eq!(&stored["complete"], &json!(true));
        let (name, _) = FIXTURES[fixture];
        let source = if cfg!(feature = "tree-sitter") && !matches!(name, "symbols.cs" | "symbols.jl") {
            "tree-sitter"
        } else {
            "scopes"
        };
        prop_assert_eq!(&stored["source"], &json!(source));
        prop_assert!(
            !stored["symbols"].as_array().unwrap().is_empty(),
            "every fixture has definitions"
        );
        prop_assert_eq!(stored, cold(&path), "{} from {:?}", path, viewport);
    }
}
