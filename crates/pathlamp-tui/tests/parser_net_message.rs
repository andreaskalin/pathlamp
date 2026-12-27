//! When the message line says that the parser failed on the file: also of a
//! reload under a prompt, and no longer than that file is shown.

mod written_common;

use pathlamp_markdown::panic_on;
use pathlamp_tui::{Event, PARSE_FAILED, Size};
use serde_json::json;
use written_common::*;

const WIDE: Size = Size {
    width: 200,
    height: 20,
};

fn on(text: &str) -> Viewer {
    let files = [("doc.md", text), ("other.md", "# Other *b*\n")];
    viewer_with(&files, WIDE, &[])
}

/// Writes `text` to the file and has it reloaded as the watcher does.
fn changed(v: &mut Viewer, text: &str) {
    v.write_file("doc.md", text);
    let path = v.path("doc.md");
    let reload = Event::Command {
        method: "doc.reload".into(),
        params: json!({"path": path}),
        reply: None,
    };
    v.view.sender().send(reload).unwrap();
    v.view.turn().unwrap();
}

fn says(v: &mut Viewer) -> bool {
    v.status().contains(PARSE_FAILED)
}

#[test]
fn a_reload_under_a_prompt_is_told_of_when_the_prompt_is_gone() {
    panic_on("message-prompt");
    for (typed, leaves) in [("", "esc"), ("two", "esc"), ("two", "enter")] {
        let mut v = on("# A *b*\n\ntwo\n");
        v.press(&["/"]);
        for key in typed.chars() {
            v.press(&[&key.to_string()]);
        }
        changed(&mut v, "# A *b*\n\ntwo\n\nmessage-prompt\n");
        v.press(&[leaves]);
        assert!(says(&mut v), "{typed:?} {leaves}: {}", v.status());
        v.press(&["j"]);
        assert!(!says(&mut v), "{typed:?} {leaves}: {}", v.status());
    }
}

#[test]
fn a_file_that_is_good_again_when_the_prompt_is_gone_is_not_told_of() {
    panic_on("message-mended");
    let mut v = on("# A *b*\n");
    v.press(&["/"]);
    changed(&mut v, "# A *b*\n\nmessage-mended\n");
    changed(&mut v, "# A *b*\n");
    v.press(&["esc"]);
    assert!(!says(&mut v), "{}", v.status());
}

#[test]
fn it_is_not_said_of_the_file_that_is_gone_to_by_a_command() {
    panic_on("message-back");
    let mut v = on("# message-back *b*\n");
    let other = v.path("other.md");
    v.ok("nav.goto", json!({"path": other}));
    v.assert_shows("Other b");
    for _ in 0..2 {
        v.ok("nav.back", json!({}));
        assert!(says(&mut v), "{}", v.status());
        v.ok("nav.forward", json!({}));
        v.assert_shows("Other b");
        assert!(!says(&mut v), "{}", v.status());
    }
}
