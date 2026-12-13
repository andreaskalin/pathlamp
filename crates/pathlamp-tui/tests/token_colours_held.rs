//! What the viewer keeps of a document's colours and when it asks for
//! them again: coming back to a document shows them at once, a new
//! revision drops them, and a jump far down a long document has the job
//! start around the new place.

mod token_colours_common;

use serde_json::json;
use token_colours_common::{SIZE, Viewer, viewing};

const FIRST: &str = "\
First, with a [link](second.md).

```rust
fn first() { let a = \"one\"; }
```
";

const SECOND: &str = "\
Second.

```rust
fn second() { let b = \"two\"; }
```
";

fn keyword(viewer: &mut Viewer, needle: &str) -> bool {
    let keyword = viewer.class("token.keyword");
    viewer.styles_of(needle)[..2]
        .iter()
        .all(|style| *style == keyword)
}

#[test]
fn going_back_to_a_document_shows_its_colours_at_once() {
    let mut viewer = viewing(&[("first.md", FIRST), ("second.md", SECOND)]);
    viewer.settle();
    viewer.ok("view.goto", json!({"target": "link", "direction": "next"}));
    viewer.ok("view.follow", json!({}));
    viewer.settle();
    assert!(keyword(&mut viewer, "fn second"));
    assert_eq!(viewer.jobs().len(), 2);
    viewer.ok("nav.back", json!({}));
    assert!(
        keyword(&mut viewer, "fn first"),
        "coloured in its first frame"
    );
    viewer.ok("nav.forward", json!({}));
    assert!(
        keyword(&mut viewer, "fn second"),
        "coloured in its first frame"
    );
    assert_eq!(
        viewer.jobs().len(),
        2,
        "no job was started for a document held"
    );
}

#[test]
fn a_document_no_longer_held_is_highlighted_again_when_it_is_shown() {
    let others: Vec<(String, String)> = (0..8)
        .map(|n| (format!("other{n}.md"), format!("Other {n}.\n")))
        .collect();
    let mut files = vec![("first.md", FIRST)];
    files.extend(
        others
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str())),
    );
    let mut viewer = viewing(&files);
    viewer.settle();
    for (name, _) in &others {
        let path = viewer.path(name);
        viewer.ok("doc.open", json!({"path": path}));
    }
    viewer.settle();
    assert_eq!(viewer.jobs().len(), 9);
    let first = viewer.path("first.md");
    viewer.ok("doc.open", json!({"path": first}));
    assert_eq!(viewer.jobs().len(), 10);
    viewer.settle();
    assert!(keyword(&mut viewer, "fn first"));
}

#[test]
fn a_closed_document_is_highlighted_again_when_it_is_opened() {
    let mut viewer = viewing(&[("first.md", FIRST), ("second.md", SECOND)]);
    viewer.settle();
    let (first, second) = (viewer.path("first.md"), viewer.path("second.md"));
    viewer.ok("doc.open", json!({"path": second}));
    viewer.ok("doc.close", json!({"path": first}));
    viewer.settle();
    std::fs::write(
        &first,
        FIRST.replace("fn first() {", "/* was fn */ fn first() {"),
    )
    .unwrap();
    viewer.ok("doc.open", json!({"path": first}));
    viewer.settle();
    assert_eq!(viewer.jobs().len(), 3, "its spans went when it was closed");
    assert_eq!(viewer.styles_of("was")[0], viewer.class("token.comment"));
    assert!(keyword(&mut viewer, "fn first"));
}

/// The cells of the screen drawn in `token.string`'s style.
fn strings(viewer: &Viewer) -> usize {
    let string = viewer.class("token.string");
    (1..SIZE.height - 1)
        .flat_map(|y| (0..SIZE.width).map(move |x| (x, y)))
        .filter(|&(x, y)| viewer.style(x, y) == string)
        .count()
}

/// The path and the revision of the document shown.
fn shown(viewer: &mut Viewer) -> (String, u64) {
    let info = viewer.ok("doc.info", json!({}));
    (
        info["path"].as_str().unwrap().to_owned(),
        info["revision"].as_u64().unwrap(),
    )
}

#[test]
fn a_new_revision_drops_the_tokens_and_is_highlighted_again() {
    let mut viewer = viewing(&[("first.md", FIRST)]);
    viewer.settle();
    viewer.ok("help.open", json!({}));
    let (path, revision) = shown(&mut viewer);
    viewer.settle();
    let jobs = viewer.jobs().len();
    assert_eq!(strings(&viewer), 0);
    viewer.feed_path(&path, revision, (1, 9), &[(0, 4000, "token.string")]);
    assert!(strings(&viewer) > 100, "{}", strings(&viewer));

    viewer.ok("help.open", json!({"columns": 2}));
    let (_, revised) = shown(&mut viewer);
    assert!(revised > revision);
    assert_eq!(strings(&viewer), 0, "the old revision's tokens are dropped");
    assert_eq!(
        viewer.jobs().len(),
        jobs + 1,
        "the new revision is highlighted"
    );
    viewer.feed_path(&path, revision, (1, 9), &[(0, 4000, "token.string")]);
    assert_eq!(
        strings(&viewer),
        0,
        "a chunk of the old revision is dropped"
    );
    viewer.feed_path(&path, revised, (1, 9), &[(0, 4000, "token.string")]);
    assert!(strings(&viewer) > 100, "{}", strings(&viewer));
}

/// A document of one Rust block of `lines` lines, from line 3 on.
fn long(lines: usize) -> String {
    let code: String = (0..lines)
        .map(|n| format!("let v{n} = \"s\"; // c\n"))
        .collect();
    format!("Long.\n\n```rust\n{code}```\n")
}

#[test]
fn after_a_jump_far_down_the_chunk_around_the_view_comes_first() {
    let mut viewer = viewing(&[("long.md", &long(1200))]);
    viewer.ok("view.goto", json!({"target": "line", "value": 1100}));
    viewer.settle();
    assert!(keyword(&mut viewer, "let v1097"));
    let events = viewer.published();
    let cancelled: Vec<&str> = events
        .iter()
        .filter(|event| event.name == "doc.finished" && event.data["state"] == "cancelled")
        .map(|event| event.data["job"].as_str().unwrap())
        .collect();
    let jobs = viewer.jobs();
    // The first job ran to its end before the jump only if the jump
    // was slower than highlighting 1200 lines.
    if jobs.len() == 1 {
        assert!(cancelled.is_empty());
        return;
    }
    assert_eq!(jobs.len(), 2, "one job for the top, one for the jump");
    assert_eq!(cancelled, [jobs[0]["job"].as_str().unwrap()]);
    let first = events
        .iter()
        .find(|event| event.name == "doc.progressed" && event.data["job"] == jobs[1]["job"])
        .expect("the second job published a chunk");
    let progress = &first.data["progress"];
    let lines = progress["first_line"].as_u64().unwrap()..=progress["last_line"].as_u64().unwrap();
    assert!(lines.contains(&1100), "{lines:?}");
}

#[test]
fn scrolling_near_the_viewport_given_starts_no_job() {
    let mut viewer = viewing(&[("long.md", &long(1200))]);
    for _ in 0..12 {
        viewer.ok("view.scroll", json!({"unit": "page", "count": 1}));
    }
    assert_eq!(viewer.jobs().len(), 1);
    viewer.settle();
    assert!(keyword(&mut viewer, "let v"));
    viewer.ok("view.goto", json!({"target": "line", "value": 1100}));
    assert_eq!(
        viewer.jobs().len(),
        1,
        "every span is held: nothing to ask for"
    );
    assert!(
        keyword(&mut viewer, "let v1097"),
        "coloured in its first frame"
    );
}
