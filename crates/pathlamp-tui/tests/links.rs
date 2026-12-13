//! Link focus on the virtual client: `view.goto target=link` and
//! `view.follow`.
//!
//! The viewer is 40 columns by 6 rows: 5 rows of document and the status
//! line. Every document links to files that exist in a directory of its
//! own.

use std::path::PathBuf;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const DOC: usize = 5;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A directory with `start.md` holding `text`, and `a.md`, `b.md`,
/// `c.md`; returns the path of `start.md`.
fn files(text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-links-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    for name in ["a", "b", "c"] {
        std::fs::write(dir.join(format!("{name}.md")), format!("# {name}\n")).unwrap();
    }
    let start = dir.join("start.md");
    std::fs::write(&start, text).unwrap();
    (tmp, start)
}

fn viewing(text: &str) -> (EventLoop, tempfile::TempDir) {
    let (tmp, path) = files(text);
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 8,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn next(view: &mut EventLoop) {
    ok(
        view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
}

fn prev(view: &mut EventLoop) {
    ok(
        view,
        "view.goto",
        json!({"target": "link", "direction": "prev"}),
    );
}

/// The file the focused link leads to: follows it, and goes back. The
/// focus does not survive that, so one view answers once.
fn followed(view: &mut EventLoop) -> String {
    let result = ok(view, "view.follow", json!({}));
    let path = result["location"]["path"].as_str().unwrap().to_owned();
    path.rsplit('/').next().unwrap().to_owned()
}

/// A fresh view of `text`, `moves` applied (`n` next, `p` prev), and the
/// file the focused link leads to.
fn after(text: &str, moves: &str) -> String {
    let (mut view, _tmp) = viewing(text);
    for step in moves.chars() {
        match step {
            'n' => next(&mut view),
            _ => prev(&mut view),
        }
    }
    followed(&mut view)
}

const THREE: &str = "[a](a.md)\n\n[b](b.md)\n\n[c](c.md)\n";

#[test]
fn next_moves_the_focus_through_the_visible_links_and_stops_at_the_last() {
    assert_eq!(after(THREE, "n"), "a.md");
    assert_eq!(after(THREE, "nn"), "b.md");
    assert_eq!(after(THREE, "nnn"), "c.md");
    assert_eq!(after(THREE, "nnnn"), "c.md", "no wrapping");
}

#[test]
fn prev_moves_back_and_stops_at_the_first() {
    assert_eq!(after(THREE, "p"), "c.md", "from nothing: the last");
    assert_eq!(after(THREE, "ppp"), "a.md");
    assert_eq!(after(THREE, "pppp"), "a.md");
    assert_eq!(after(THREE, "nnp"), "a.md");
}

#[test]
fn view_goto_link_without_a_direction_is_an_error() {
    let (mut view, _tmp) = viewing(THREE);
    let error = dispatch(&mut view, "view.goto", json!({"target": "link"})).unwrap_err();
    assert_eq!(error["code"], -32602);
}

#[test]
fn a_link_outside_the_viewport_is_not_selected_until_it_is_scrolled_to() {
    let filler = (1..=12)
        .map(|n| format!("line {n}\n\n"))
        .collect::<String>();
    let text = format!("[a](a.md)\n\n{filler}[b](b.md)\n");
    assert_eq!(after(&text, "nn"), "a.md", "b is below the screen");
    let (mut view, _tmp) = viewing(&text);
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    next(&mut view);
    assert_eq!(followed(&mut view), "b.md");
    let (mut view, _tmp) = viewing(&text);
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    prev(&mut view);
    prev(&mut view);
    assert_eq!(followed(&mut view), "b.md", "a is above the screen");
}

#[test]
fn a_link_wrapped_over_several_lines_is_one_link() {
    let text = "[one two three four five six seven eight nine ten](a.md) end\n\n[b](b.md)\n";
    assert_eq!(after(text, "nn"), "b.md");
    assert_eq!(after(text, "nnp"), "a.md");
}

#[test]
fn view_follow_with_no_link_focused_is_error_1002() {
    let (mut view, _tmp) = viewing(THREE);
    let error = dispatch(&mut view, "view.follow", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002);
}

#[test]
fn a_changed_document_clears_the_focus() {
    let (mut view, _tmp) = viewing(THREE);
    next(&mut view);
    ok(&mut view, "view.follow", json!({}));
    let error = dispatch(&mut view, "view.follow", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002);
}

#[test]
fn view_follow_changes_the_location_and_the_view_shows_it() {
    let (mut view, _tmp) = viewing(THREE);
    next(&mut view);
    next(&mut view);
    let result = ok(&mut view, "view.follow", json!({}));
    assert_eq!(result["kind"], "location");
    let info = ok(&mut view, "doc.info", json!({}));
    assert!(info["path"].as_str().unwrap().ends_with("b.md"), "{info}");
    let screen = ok(&mut view, "view.render", json!({}));
    assert_eq!(screen["lines"][1], "# b");
}

#[test]
fn tab_then_enter_follow_the_focused_link() {
    let (mut view, _tmp) = viewing(THREE);
    ok(&mut view, "keys.feed", json!({"keys": "tab"}));
    ok(&mut view, "keys.feed", json!({"keys": "enter"}));
    let info = ok(&mut view, "doc.info", json!({}));
    assert!(info["path"].as_str().unwrap().ends_with("a.md"), "{info}");
}

#[test]
fn following_reports_the_cursor_so_that_back_restores_it() {
    let (mut view, _tmp) = viewing(THREE);
    next(&mut view);
    next(&mut view);
    ok(&mut view, "view.follow", json!({}));
    ok(&mut view, "nav.back", json!({}));
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(info["cursor"], 3, "{info}");
}

#[test]
fn an_external_link_followed_where_nothing_can_copy_says_so_and_nothing_is_opened() {
    let (mut view, _tmp) = viewing("[x](https://example.org/page)\n");
    ok(&mut view, "keys.feed", json!({"keys": "tab"}));
    let before = ok(&mut view, "doc.info", json!({}));
    let fed = ok(&mut view, "keys.feed", json!({"keys": "enter"}));
    assert!(fed.to_string().contains("external"), "{fed}");
    assert_eq!(ok(&mut view, "doc.info", json!({})), before);
    let screen = ok(&mut view, "view.render", json!({}));
    let status = screen["lines"][7].as_str().unwrap();
    // The default policy copies (`nav.external_open`), and this
    // session has no `clip.copy`: its absence is what is told.
    assert!(status.contains("unknown command"), "{status}");
    assert!(!status.contains("copied:"), "{status}");
}

/// The rows of the document, each cell marked `R` when drawn reversed,
/// `_` when underlined, and `.` otherwise.
fn style_rows(view: &mut EventLoop) -> Vec<String> {
    let rows: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    (0..DOC)
        .map(|y| {
            let marks: String = (0..rows[y + 1].chars().count())
                .map(|x| {
                    let style = view
                        .front_end()
                        .style_at(u16::try_from(x).unwrap(), u16::try_from(y + 1).unwrap())
                        .unwrap();
                    if style.reverse {
                        'R'
                    } else if style.underline != pathlamp_theme::Underline::None {
                        '_'
                    } else {
                        '.'
                    }
                })
                .collect();
            format!("{marks}|{}", rows[y + 1])
        })
        .collect()
}

#[test]
fn view_render_shows_the_focused_link_distinct_from_the_others() {
    let (mut view, _tmp) = viewing(THREE);
    next(&mut view);
    next(&mut view);
    insta::assert_snapshot!(style_rows(&mut view).join("\n"));
}

/// A directory `sub` with `one.md` and `two.md`, linked from a start
/// document; the view has followed the link and shows the listing.
fn in_listing() -> (EventLoop, PathBuf, tempfile::TempDir) {
    let (mut view, tmp) = viewing("[sub](sub/)\n");
    let sub = view_dir(&mut view).join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("one.md"), "# one\n").unwrap();
    std::fs::write(sub.join("two.md"), "# two\n").unwrap();
    ok(&mut view, "keys.feed", json!({"keys": "tab"}));
    ok(&mut view, "keys.feed", json!({"keys": "enter"}));
    (view, sub, tmp)
}

fn view_dir(view: &mut EventLoop) -> PathBuf {
    let info = ok(view, "doc.info", json!({}));
    PathBuf::from(info["path"].as_str().unwrap())
        .parent()
        .unwrap()
        .to_owned()
}

#[test]
fn enter_in_a_directory_document_opens_the_entry_under_the_cursor() {
    let (mut view, sub, _tmp) = in_listing();
    let info = ok(&mut view, "doc.info", json!({}));
    assert!(info["path"].as_str().unwrap().ends_with("sub"), "{info}");
    ok(&mut view, "keys.feed", json!({"keys": "j"}));
    ok(&mut view, "keys.feed", json!({"keys": "enter"}));
    let info = ok(&mut view, "doc.info", json!({}));
    assert_eq!(
        info["path"].as_str().unwrap(),
        sub.join("two.md").to_str().unwrap(),
        "{info}"
    );
    ok(&mut view, "nav.back", json!({}));
    let info = ok(&mut view, "doc.info", json!({}));
    assert!(info["path"].as_str().unwrap().ends_with("sub"), "{info}");
    let view_info = ok(&mut view, "view.info", json!({}));
    assert_eq!(view_info["cursor"], 2, "{view_info}");
}

#[test]
fn a_focused_link_in_a_directory_document_is_followed_as_before() {
    let (mut view, sub, _tmp) = in_listing();
    next(&mut view);
    next(&mut view);
    let result = ok(&mut view, "view.follow", json!({}));
    assert_eq!(
        result["location"]["path"].as_str().unwrap(),
        sub.join("two.md").to_str().unwrap(),
        "{result}"
    );
}
