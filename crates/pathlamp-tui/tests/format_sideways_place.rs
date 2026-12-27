//! A place that was left scrolled sideways, gone back to in the other view
//! of its document (`view.format`), begins at the left edge: the columns
//! were counted in rows that are not there. In the same view it is scrolled
//! as it was left. For markdown, rendered and as it is written, and for
//! JSON, formatted and as it is written.

mod written_common;

use serde_json::json;
use written_common::*;

const SCROLL: u64 = 12;

/// A markdown file with a wide code line and a JSON file with wide values,
/// 60 lines each; the wide line is line 4 of both.
fn files() -> [(&'static str, String); 3] {
    let wide = "wide_".repeat(40);
    let markdown = format!("# T\n\n```\n{wide}\n```\n\n{}", "text\n\n".repeat(27));
    let record = format!("{{\"id\":1,\"s\":\"{wide}\"}}");
    let json = format!("[\n{}\n]\n", vec![record; 58].join(",\n"));
    [
        ("doc.md", markdown),
        ("data.json", json),
        ("other.md", "# Other\n".to_owned()),
    ]
}

/// A viewer on `name`, formatted or rendered when `enabled`, at line 4 and
/// scrolled sideways.
fn scrolled(name: &str, enabled: bool) -> Viewer {
    let files = files();
    let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    let options = [("format.auto", json!("never"))];
    let mut v = viewer_with(&files, SIZE, &options);
    let path = v.path(name);
    v.ok("doc.open", json!({"path": path}));
    v.ok("view.format", json!({"enabled": enabled}));
    v.go_to(4);
    if (name, enabled) == ("doc.md", true) {
        // A code block wraps unless it is told not to.
        v.ok("view.wrap", json!({"enabled": false}));
    }
    v.ok("view.hscroll", json!({"offset": SCROLL}));
    assert_eq!(v.info()["hscroll"], json!(SCROLL), "the premise");
    v
}

fn cases() -> impl Iterator<Item = (&'static str, bool)> {
    ["doc.md", "data.json"]
        .into_iter()
        .flat_map(|name| [(name, true), (name, false)])
}

fn down(v: &mut Viewer, name: &str) {
    let path = v.path(name);
    v.ok("nav.goto", json!({"path": path, "line": 50}));
}

#[test]
fn back_in_the_other_view_begins_at_the_left_edge() {
    for (name, enabled) in cases() {
        let mut v = scrolled(name, enabled);
        down(&mut v, name);
        v.ok("view.format", json!({}));
        v.ok("nav.back", json!({}));
        assert_eq!(v.line(), 4, "{name} {enabled}");
        assert_eq!(v.info()["hscroll"], json!(0), "{name} {enabled}");
        // And so does the place gone to, which was not scrolled.
        v.ok("nav.forward", json!({}));
        assert_eq!(v.info()["hscroll"], json!(0), "{name} {enabled}");
    }
}

/// A JSON file nobody chose a view for is shown as `format.auto` says when it
/// is come back to, which may be the other view.
#[test]
fn back_from_another_file_to_the_other_view_begins_at_the_left_edge() {
    let files = files();
    let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    for (left_in, back_in) in [("always", "never"), ("never", "always")] {
        let mut v = viewer_with(&files, SIZE, &[("format.auto", json!(left_in))]);
        let (data, other) = (v.path("data.json"), v.path("other.md"));
        v.ok("doc.open", json!({"path": data}));
        v.go_to(4);
        v.ok("view.hscroll", json!({"offset": SCROLL}));
        assert_eq!(v.info()["hscroll"], json!(SCROLL), "the premise");
        v.ok("doc.open", json!({"path": other}));
        v.set("format.auto", back_in);
        v.ok("nav.back", json!({}));
        let formatted = json!(back_in == "always");
        assert_eq!(v.format()["formatted"], formatted, "the premise");
        assert_eq!(v.info()["hscroll"], json!(0), "back at {back_in}");
    }
}

#[test]
fn a_search_given_up_in_the_other_view_begins_at_the_left_edge() {
    for (name, enabled) in cases() {
        for column in [false, true] {
            let mut v = scrolled(name, enabled);
            v.ok("view.column", json!({"enabled": column}));
            v.ok("search.start", json!({"pattern": "wide"}));
            v.ok("view.format", json!({}));
            v.ok("search.abort", json!({}));
            let what = format!("{name} {enabled} {column}");
            assert_eq!(v.info()["hscroll"], json!(0), "{what}");
            assert_eq!(v.line(), 4, "{what}");
        }
    }
}

/// Guard: in the view it was left in the place is as it was left.
#[test]
fn back_in_the_same_view_is_scrolled_as_it_was_left() {
    for (name, enabled) in cases() {
        for switches in [0, 2] {
            let mut v = scrolled(name, enabled);
            let before = v.place();
            down(&mut v, name);
            for _ in 0..switches {
                v.ok("view.format", json!({}));
            }
            v.ok("nav.back", json!({}));
            assert_eq!(v.place(), before, "{name} {enabled} {switches}");
        }
    }
}
