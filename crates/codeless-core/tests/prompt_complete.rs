//! `prompt.complete` through `Session::dispatch`.

use std::fs;

use codeless_core::Session;
use serde_json::{Value, json};

fn complete(line: &str, cursor: usize) -> Value {
    Session::new()
        .dispatch("prompt.complete", json!({"line": line, "cursor": cursor}))
        .unwrap()
}

fn candidates(result: &Value) -> Vec<&str> {
    result["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect()
}

#[test]
fn a_namespace_completes_to_all_its_commands() {
    let result = complete("nav.", 4);
    assert_eq!(result["prefix"], "nav.");
    assert_eq!(
        candidates(&result),
        [
            "nav.back",
            "nav.breadcrumbs",
            "nav.follow",
            "nav.forward",
            "nav.goto",
            "nav.history",
            "nav.jump",
            "nav.update",
            "nav.visited"
        ]
    );
}

#[test]
fn a_common_prefix_is_the_most_that_is_inserted() {
    let result = complete("nav.f", 5);
    assert_eq!(result["prefix"], "nav.fo");
    assert_eq!(candidates(&result), ["nav.follow", "nav.forward"]);
    let result = complete("nav.fo", 6);
    assert_eq!(result["prefix"], "nav.fo");
    assert_eq!(candidates(&result).len(), 2);
}

#[test]
fn a_single_match_completes_to_the_whole_command() {
    let result = complete("nav.fol", 7);
    assert_eq!(result["prefix"], "nav.follow");
    assert_eq!(candidates(&result), ["nav.follow"]);
}

#[test]
fn no_match_is_an_empty_result_not_an_error() {
    let result = complete("zzz", 3);
    assert_eq!(result, json!({"prefix": "", "candidates": []}));
    assert_eq!(complete("zzz.x un", 8)["candidates"], json!([]));
}

#[test]
fn parameter_names_complete_once_the_method_is_known() {
    let result = complete("fs.list pa", 10);
    assert_eq!(result["prefix"], "path=");
    assert_eq!(candidates(&result), ["path="]);
    let all = complete("fs.list ", 8);
    assert_eq!(candidates(&all), ["hidden=", "ignore=", "path=", "sort="]);
}

#[test]
fn a_cursor_past_the_end_is_the_end_and_the_rest_of_the_line_is_ignored() {
    assert_eq!(complete("nav.fol", 99)["prefix"], "nav.follow");
    assert_eq!(complete("nav.fol xyz", 7)["prefix"], "nav.follow");
}

#[test]
fn the_cursor_counts_graphemes() {
    let line = "fs.list e\u{301}\u{301} pa";
    assert_eq!(complete(line, 12)["prefix"], "path=");
    assert_eq!(complete(line, 9)["candidates"], json!([]));
}

#[test]
fn schema_values_and_booleans_complete() {
    assert_eq!(
        candidates(&complete("fs.list sort=", 13)),
        ["name", "size", "mtime", "kind"]
    );
    assert_eq!(candidates(&complete("fs.list hidden=t", 16)), ["true"]);
}

#[test]
fn option_names_complete_for_config_commands() {
    let result = complete("config.get name=term.", 21);
    assert_eq!(result["prefix"], "term.");
    assert_eq!(
        candidates(&result),
        [
            "term.alternate_screen",
            "term.mouse",
            "term.quit_if_one_screen"
        ]
    );
}

#[test]
fn key_profiles_complete_for_keys_profile() {
    assert_eq!(
        candidates(&complete("keys.profile name=", 18)),
        ["vi", "emacs", "less"]
    );
    assert_eq!(complete("keys.profile name=e", 19)["prefix"], "emacs");
}

#[test]
fn paths_complete_with_directories_marked_and_sorted() {
    let base = std::env::temp_dir().join(format!("codeless-complete-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("docs/sub")).unwrap();
    for file in ["docs/b.md", "docs/a.md", "docs/a b.md", "docs/.hidden"] {
        fs::write(base.join(file), "x\n").unwrap();
    }
    let dir = base.to_str().unwrap();
    let line = format!("fs.stat path={dir}/docs/");
    let result = complete(&line, line.chars().count());
    let expected: Vec<String> = ["a.md", "b.md", "sub/"]
        .iter()
        .map(|n| format!("{dir}/docs/{n}"))
        .collect();
    assert_eq!(candidates(&result), expected);
    let line = format!("fs.stat path={dir}/do");
    assert_eq!(
        complete(&line, line.chars().count())["prefix"],
        format!("{dir}/docs/")
    );
    let line = format!("fs.stat path={dir}/docs/.");
    assert_eq!(
        candidates(&complete(&line, line.chars().count())),
        [format!("{dir}/docs/.hidden")]
    );
    let line = format!("fs.stat path={dir}/missing/");
    assert_eq!(
        complete(&line, line.chars().count())["candidates"],
        json!([])
    );
    let _ = fs::remove_dir_all(&base);
}

/// A project with `docs/` and `tools/` at the root and `a/b/doc.md` holding `docs-b/`
/// beside it; `a/b/doc.md` is open in the returned session.
fn session_in_project(name: &str) -> (Session, std::path::PathBuf) {
    let base = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-complete-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    for dir in [".git", "docs", "tools", "a/b/docs-b", "a/b/zeta"] {
        fs::create_dir_all(base.join(dir)).unwrap();
    }
    fs::write(base.join("a/b/doc.md"), "# doc\n").unwrap();
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({"path": base.join("a/b/doc.md")}))
        .unwrap();
    (session, base)
}

fn complete_in(session: &mut Session, line: &str) -> Value {
    session
        .dispatch(
            "prompt.complete",
            json!({"line": line, "cursor": line.chars().count()}),
        )
        .unwrap()
}

#[test]
fn a_relative_path_completes_beside_the_open_document_first() {
    let (mut session, base) = session_in_project("beside");
    let result = complete_in(&mut session, "fs.stat path=do");
    assert_eq!(candidates(&result), ["doc.md", "docs-b/"]);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_relative_path_matching_nothing_beside_the_document_completes_from_the_root() {
    let (mut session, base) = session_in_project("root");
    let result = complete_in(&mut session, "fs.stat path=to");
    assert_eq!(candidates(&result), ["tools/"]);
    let result = complete_in(&mut session, "fs.stat path=zzz");
    assert_eq!(result, json!({"prefix": "", "candidates": []}));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_relative_path_from_a_directory_listing_completes_inside_it() {
    let (mut session, base) = session_in_project("dir-inside");
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::write(base.join("sub/a.txt"), "inside\n").unwrap();
    session
        .dispatch("dir.open", json!({"path": base.join("sub")}))
        .unwrap();
    let result = complete_in(&mut session, "fs.stat path=a.");
    assert_eq!(candidates(&result), ["a.txt"]);
    let _ = fs::remove_dir_all(&base);
}
