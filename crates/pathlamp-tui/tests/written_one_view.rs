//! `view.format` on a document that has only one view (markdown 6,
//! markdown-as-written): error 1002, the message line says so, and the
//! place stays. Source code, text, a CSV table, a diff, the help, a list
//! and a directory have one.

#[cfg(unix)]
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
mod written_common;

use serde_json::json;
use written_common::*;

/// What the message says.
const ONE_VIEW: &str = "only one view";

/// Wide enough for the message beside the path.
const WIDE: pathlamp_tui::Size = pathlamp_tui::Size {
    width: 200,
    height: 20,
};

/// `view.format`, each way there is to ask, and the key.
#[track_caller]
fn assert_one_view(v: &mut Viewer, what: &str) {
    assert!(v.info().get("format").is_none(), "{what}");
    let before = v.place();
    for params in [
        json!({}),
        json!({"enabled": true}),
        json!({"enabled": false}),
    ] {
        let error = v.dispatch("view.format", params).unwrap_err();
        assert_eq!(error["code"], json!(1002), "{what}: {error}");
        assert_eq!(error["data"]["kind"], json!("view.not_data"), "{error}");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains(ONE_VIEW), "{what}: {error}");
        assert_eq!(v.place(), before, "{what}");
    }
    v.press(&["="]);
    assert_eq!(v.place(), before, "{what}");
    assert!(v.status().contains(ONE_VIEW), "{what}: {}", v.status());
    assert!(v.info().get("format").is_none(), "{what}");
}

fn lines() -> String {
    (1..=60)
        .map(|n| format!("line {n} {}\n", "word ".repeat(n % 7)))
        .collect()
}

#[test]
fn source_code_text_and_a_table_have_one_view() {
    let code: String = (1..=60).map(|n| format!("fn f{n}() {{}}\n")).collect();
    let table: String = (0..60).map(|n| format!("a{n},b{n}\n")).collect();
    for (name, text) in [
        ("main.rs", &code),
        ("notes.txt", &lines()),
        ("t.csv", &table),
    ] {
        for column in [false, true] {
            let mut v = viewer_with(&[(name, text)], WIDE, &[]);
            v.go_to(33);
            if column {
                v.ok("view.column", json!({"enabled": true}));
            }
            assert_one_view(&mut v, name);
        }
    }
}

#[test]
fn a_list_has_one_view_and_leaves_the_file_it_is_of_alone() {
    let mut v = viewer_with(&[("doc.md", &lines()), ("a.md", "# A\n")], WIDE, &[]);
    v.ok("search.filter_lines", json!({"pattern": "line"}));
    v.ok("view.scroll", json!({"unit": "line", "count": 5}));
    assert_one_view(&mut v, "a list");
    v.ok("nav.back", json!({}));
    assert_eq!(v.current(), "doc.md");
    assert_eq!(v.format(), as_rendered());
}

/// The help is markdown to the core, and not a file: it has no other view.
#[test]
fn the_help_has_one_view_and_leaves_the_file_behind_it_alone() {
    let mut v = viewer_with(&[("doc.md", "a **b** c\n")], WIDE, &[]);
    v.ok("help.open", json!({}));
    v.ok("view.scroll", json!({"unit": "line", "count": 5}));
    assert_one_view(&mut v, "the help");
    v.ok("nav.back", json!({}));
    assert_eq!(v.format(), as_rendered());
    v.write_out();
    v.ok("help.open", json!({}));
    assert_one_view(&mut v, "the help over a file as written");
    v.ok("nav.back", json!({}));
    v.assert_written("a **b** c");
}

#[test]
fn a_directory_has_one_view() {
    let mut v = viewer_with(&[("docs/a.md", "# A\n"), ("docs/b.md", "# B\n")], WIDE, &[]);
    // A session that shows the directory and no file.
    let path = v.path("docs/a.md");
    v.ok("doc.close", json!({"path": path}));
    let docs = v.path("docs");
    v.ok("doc.open", json!({"path": docs}));
    for params in [json!({}), json!({"enabled": false})] {
        let before = v.screen();
        let error = v.dispatch("view.format", params).unwrap_err();
        assert_eq!(error["code"], json!(1002), "{error}");
        assert!(error["message"].as_str().unwrap().contains(ONE_VIEW));
        assert_eq!(v.screen(), before);
    }
}

#[cfg(unix)]
#[test]
fn a_diff_of_a_markdown_file_has_one_view() {
    let mut repo = git_support::Repo::new("tui-written-diff");
    repo.write("doc.md", b"# T\n\na **b** c\n");
    repo.commit("Add doc");
    repo.write("doc.md", b"# T\n\na **b** d\n");
    let mut v = viewer_with(&[("doc.md", "# T\n")], WIDE, &[]);
    let file = repo.path("doc.md");
    v.ok("git.diff", json!({"path": file}));
    v.settle();
    assert_eq!(v.ok("doc.info", json!({}))["kind"], "diff");
    assert_one_view(&mut v, "a diff");
}
