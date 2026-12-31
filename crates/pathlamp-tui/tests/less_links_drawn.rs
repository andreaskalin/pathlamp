//! What there is to follow is what the reader sees (P121): a selected
//! link beside the screen is not followed by a key, and in a list one of
//! which nothing is on the screen is not followed at all.

mod less_links_common;
mod no_watch;

use less_links_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

fn context(view: &mut EventLoop) -> String {
    ok(view, "pane.list", json!({}))["context"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A less viewer on a table whose only row is `cells`, laid out at its
/// full width and scrolled a column sideways, with rows below it to
/// scroll to. The first scroll from 0 lays the text out anew, which would
/// end a selection.
fn table(cells: &[&str]) -> (EventLoop, tempfile::TempDir) {
    let header = vec!["h"; cells.len()].join(" | ");
    let divider = vec!["---"; cells.len()].join("|");
    let row = cells.join(" | ");
    let below = "\n\np1\n\np2\n\np3\n\np4\n\np5\n";
    let (mut view, tmp) = less(&format!("| {header} |\n|{divider}|\n| {row} |{below}"));
    let wraps = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(wraps["kind"], "table", "premise");
    sideways(&mut view, 1);
    (view, tmp)
}

fn sideways(view: &mut EventLoop, offset: usize) {
    ok(view, "view.hscroll", json!({ "offset": offset }));
}

const WIDE: [&str; 5] = [
    "one",
    "[x](a.md)",
    "some words go here",
    "and some more words",
    "[y](b.md)",
];

// ----- a link beside the screen

#[test]
fn a_link_right_of_the_screen_is_not_followed_until_it_is_scrolled_to() {
    let (mut view, _tmp) = table(&WIDE);
    key(&mut view, "tab tab");
    // `tab` scrolled to it.
    sideways(&mut view, 1);
    assert!(!body(&mut view).contains('y'), "premise: right of it");
    assert_eq!(context(&mut view), "document");
    sideways(&mut view, 30);
    assert!(body(&mut view).contains('y'), "premise: scrolled to");
    follows(&mut view, "enter", "b.md");
}

#[test]
fn a_link_left_of_the_screen_is_not_followed() {
    let (mut view, _tmp) = table(&WIDE);
    key(&mut view, "tab .");
    assert!(!body(&mut view).contains('x'), "premise: left of it");
    goes_down(&mut view, "enter");
}

#[test]
fn a_link_in_the_first_column_which_stays_is_followed_scrolled_sideways() {
    let mut cells = WIDE;
    cells[0] = "[z](c.md)";
    let (mut view, _tmp) = table(&cells);
    key(&mut view, "tab . .");
    assert!(body(&mut view).contains('z'), "premise: it stays");
    follows(&mut view, "enter", "c.md");
}

/// A link of one character of two columns, which is drawn whole or not at
/// all, moved a column at a time over the right edge, the edge of the
/// first column and, with one too wide to stay, the left edge.
#[test]
fn a_link_is_followed_exactly_where_its_character_is_drawn() {
    let words = "w".repeat(60);
    for first in ["1", "a first column of 34 columns wide."] {
        let cells = [first, &words[..30], "[漢](a.md)", &words];
        let (mut view, _tmp) = table(&cells);
        key(&mut view, "tab");
        let mut seen = [0, 0];
        for offset in 1..85 {
            sideways(&mut view, offset);
            let drawn = body(&mut view).contains('漢');
            seen[usize::from(drawn)] += 1;
            let wanted = if drawn { "link" } else { "document" };
            let at = body(&mut view);
            assert_eq!(context(&mut view), wanted, "{first}, {offset}:\n{at}");
        }
        assert!(seen.iter().all(|&n| n > 10), "premise: {seen:?}");
    }
}

// ----- a list, where a selected entry out of sight counts as none

/// A viewer in `profile` on the list of the 30 lines of `lines.txt`, all
/// matching.
fn long_list(profile: &str) -> (EventLoop, tempfile::TempDir) {
    let text: String = (1..=30).map(|n| format!("x{n}\n")).collect();
    let (mut view, tmp) = opened("lines.txt", &text, profile);
    filter(&mut view);
    (view, tmp)
}

/// A page and two entries on, as by the wheel, which leaves the choice.
fn wheel_away(view: &mut EventLoop) {
    let page = json!({"unit": "page", "keep_selection": true});
    ok(view, "view.scroll", page);
    wheel_line(view, 1);
    wheel_line(view, 1);
}

fn filter(view: &mut EventLoop) {
    ok(
        view,
        "search.filter_lines",
        json!({"pattern": "x", "mode": "regex"}),
    );
    assert_eq!(at(view), ("results".to_owned(), 1), "premise");
}

#[test]
fn an_entry_selected_and_scrolled_off_a_list_gives_way_to_the_one_at_the_cursor() {
    for profile in ["less", "vi", "emacs"] {
        let (mut view, _tmp) = long_list(profile);
        key(&mut view, "tab tab");
        wheel_away(&mut view);
        let (name, line) = at(&mut view);
        assert!(name == "results" && line > 6, "premise: {name} {line}");
        follows(&mut view, "enter", "lines.txt");
        assert_eq!(at(&mut view).1, line, "{profile}");
    }
}

#[test]
fn an_entry_selected_and_scrolled_off_a_directory_gives_way_to_the_one_at_the_cursor() {
    for profile in ["less", "vi", "emacs"] {
        let (mut view, tmp) = opened("start.txt", "nothing\n", profile);
        let list = tmp.path().join("list");
        std::fs::create_dir(&list).unwrap();
        for n in 10..40 {
            std::fs::write(list.join(format!("{n}.txt")), "text\n").unwrap();
        }
        ok(&mut view, "doc.open", json!({ "path": list }));
        key(&mut view, "tab tab");
        wheel_away(&mut view);
        let (name, line) = at(&mut view);
        assert!(name == "list" && line > 6, "premise: {name} {line}");
        follows(&mut view, "enter", &format!("{}.txt", line + 9));
    }
}

/// An entry of 50 columns is all left of the screen where one of 200 is
/// scrolled to its end.
#[test]
fn an_entry_selected_and_left_of_a_chopped_list_gives_way_to_the_one_at_the_cursor() {
    for profile in ["less", "vi", "emacs"] {
        let text = format!("x{}\nx{}\n", "a".repeat(49), "b".repeat(199));
        let (mut view, _tmp) = opened("lines.txt", &text, profile);
        filter(&mut view);
        ok(&mut view, "view.wrap", json!({"enabled": false}));
        key(&mut view, "tab");
        wheel_line(&mut view, 1);
        sideways(&mut view, 20);
        assert!(body(&mut view).contains('a'), "premise: still there");
        assert_eq!(at(&mut view).1, 2, "premise");
        sideways(&mut view, 100);
        assert!(!body(&mut view).contains('a'), "premise: left of it");
        follows(&mut view, "enter", "lines.txt");
        assert_eq!(at(&mut view).1, 2, "{profile}");
    }
}

/// On the screen it is the one followed, from where the wheel left the
/// cursor.
#[test]
fn an_entry_selected_and_on_the_screen_is_followed_after_the_wheel() {
    for profile in ["less", "vi", "emacs"] {
        let (mut view, _tmp) = long_list(profile);
        key(&mut view, "tab tab");
        wheel_line(&mut view, 1);
        wheel_line(&mut view, 1);
        assert_ne!(at(&mut view).1, 2, "premise");
        follows(&mut view, "enter", "lines.txt");
        assert_eq!(at(&mut view).1, 2, "{profile}");
    }
}

/// Elsewhere there is no entry to open in its place.
#[test]
fn view_follow_follows_no_link_out_of_sight_in_other_documents() {
    let (mut view, _tmp) = less(AT_THE_TOP);
    key(&mut view, "tab");
    wheel_to_top(&mut view, 6);
    assert!(!body(&mut view).contains('a'), "premise: off the screen");
    none_to_follow(&mut view);
    let (mut view, _tmp) = table(&WIDE);
    key(&mut view, "tab tab");
    // `tab` scrolled to it.
    sideways(&mut view, 1);
    assert!(!body(&mut view).contains('y'), "premise: right of it");
    none_to_follow(&mut view);
}

/// `view.follow` is refused and goes nowhere.
#[track_caller]
fn none_to_follow(view: &mut EventLoop) {
    let error = dispatch(view, "view.follow", json!({})).expect_err("nothing to follow");
    assert_eq!(error["data"]["kind"], "view.no_link", "{error}");
    assert_eq!(current(view), "start.md");
}

/// A label typed says which entry, also when the list was scrolled under
/// the hints.
#[test]
fn a_hint_opens_its_own_entry_out_of_sight_too() {
    let (mut view, _tmp) = long_list("less");
    let shown = ok(&mut view, "hints.show", json!({}));
    let label = shown["labels"][1]["label"].as_str().unwrap().to_owned();
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    assert!(at(&mut view).1 > 6, "premise");
    for typed in label.chars() {
        ok(&mut view, "hints.type", json!({"key": typed.to_string()}));
    }
    assert_eq!(at(&mut view), ("lines.txt".to_owned(), 2));
}
