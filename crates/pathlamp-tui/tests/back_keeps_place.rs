//! Back, Forward and `nav.jump` return the cursor to the line it was on,
//! and on a screen of unchanged size show the screen that was left, also
//! when the top of that screen cut a wrapped line.
//!
//! "The screen" here is the rows of the document (not the bars), the row
//! of the screen the cursor is on, the cursor's source line, the
//! horizontal scroll and, with the cursor mode on, its character. The
//! text of line `n` is words `NNwKKK`, so that every row of the screen
//! says where in the document it is. At width 20 two words go on a row.

mod back_keeps_place_common;

use back_keeps_place_common::*;
use proptest::prelude::*;
use serde_json::json;

/// The same screen after every way back, from a top cut in a wrapped
/// line.
#[track_caller]
fn same_screen_over_a_cut_top(kind: Kind, walk: Walk, col: Option<usize>) {
    for way in WAYS {
        let mut viewer = Viewer::of(kind, &MIXED, WIDTH, HEIGHT);
        let (left, back) = there_and_back(
            &mut viewer,
            way,
            |viewer| {
                viewer.go(walk);
                if let Some(col) = col {
                    viewer.column(col);
                }
            },
            |_| {},
        );
        assert!(top_is_cut(&left), "{kind:?}: the top is not cut: {left:#?}");
        assert_eq!(back, left, "{kind:?}, {way:?}, walk {walk:?}");
    }
}

#[test]
fn text_with_the_cursor_low_on_the_screen() {
    same_screen_over_a_cut_top(Kind::Text, WALKS[0], None);
}

#[test]
fn text_with_the_cursor_in_the_middle_of_the_screen() {
    same_screen_over_a_cut_top(Kind::Text, WALKS[1], None);
}

#[test]
fn text_with_the_cursor_high_on_the_screen() {
    same_screen_over_a_cut_top(Kind::Text, WALKS[2], None);
}

#[test]
fn text_with_the_cursor_on_a_later_row_of_a_wrapped_line() {
    same_screen_over_a_cut_top(Kind::Text, WALKS[3], None);
}

#[test]
fn text_in_the_cursor_mode() {
    for walk in WALKS {
        same_screen_over_a_cut_top(Kind::Text, walk, Some(9));
    }
}

#[test]
fn markdown_over_a_cut_paragraph() {
    for down in [12, 14] {
        same_screen_over_a_cut_top(Kind::Markdown, (down, None), None);
    }
}

#[test]
fn code_over_a_cut_line() {
    for walk in [WALKS[0], WALKS[2]] {
        same_screen_over_a_cut_top(Kind::Code, walk, None);
    }
}

#[test]
fn a_later_row_of_a_wrapped_line_under_an_uncut_top() {
    // Down two rows: a later row, with the first row of line 1 at the top.
    for way in WAYS {
        let mut viewer = Viewer::of(Kind::Text, &MIXED, WIDTH, HEIGHT);
        let (left, back) = there_and_back(&mut viewer, way, |viewer| viewer.walk(2, 0), |_| {});
        assert!(!top_is_cut(&left), "{left:#?}");
        assert_eq!(left.cursor_row, 2, "{left:#?}");
        assert_eq!(back, left, "{way:?}");
    }
}

#[test]
fn a_results_list_stepped_by_entry() {
    let mut any_cut = false;
    for (down, up) in LIST_WALKS {
        for way in WAYS {
            let mut viewer = Viewer::of(Kind::Results, &MIXED, WIDTH, HEIGHT);
            let (left, back) =
                there_and_back(&mut viewer, way, |viewer| viewer.walk(down, up), |_| {});
            any_cut |= top_is_cut(&left);
            assert_eq!(back, left, "{way:?}, walk {down} {up}");
        }
    }
    assert!(any_cut, "no walk left the top cut");
}

#[test]
fn enter_on_a_hit_and_back_returns_to_the_entry() {
    for (down, up) in [(5, 0), (8, 0), (11, 2)] {
        for (follow, back_key) in [("enter", "H"), ("enter", "left")] {
            let mut viewer = Viewer::of(Kind::Results, &MIXED, WIDTH, HEIGHT);
            viewer.walk(down, up);
            let left = viewer.shot();
            viewer.keys(follow);
            assert_eq!(
                viewer.kind(),
                "text",
                "walk {down} {up}: {:#?}",
                viewer.shot()
            );
            viewer.keys(back_key);
            assert_eq!(viewer.shot(), left, "walk {down} {up}, {back_key}");
        }
    }
}

#[test]
fn view_follow_on_a_hit_and_nav_back_returns_to_the_entry() {
    let mut viewer = Viewer::of(Kind::Results, &MIXED, WIDTH, HEIGHT);
    viewer.walk(7, 0);
    let left = viewer.shot();
    assert!(top_is_cut(&left), "{left:#?}");
    viewer.ok("view.follow", json!({}));
    assert_eq!(viewer.kind(), "text", "nothing was followed");
    viewer.ok("nav.back", json!({}));
    assert_eq!(viewer.shot(), left);
}

/// The case the story was found with: entries of 6, 5, 1 and 1 rows.
#[test]
fn g_then_another_file_and_back_is_on_the_last_entry_again() {
    let mut viewer = Viewer::of(Kind::Results, &[12, 9, 2, 1], WIDTH, HEIGHT);
    viewer.keys("G");
    let left = viewer.shot();
    assert_eq!(left.line, 4, "{left:#?}");
    viewer.goto_other();
    viewer.ok("nav.back", json!({}));
    assert_eq!(viewer.shot(), left);
}

#[test]
fn a_followed_link_and_back_shows_the_screen_left() {
    let mut text: Vec<String> = (1..=6).map(|n| words(n, 9)).collect();
    text.push("[go](other.txt)".to_owned());
    text.extend((8..=10).map(|n| words(n, 5)));
    let text = text.join("\n\n") + "\n";
    for down in [20, 23, 24] {
        for (keys, back) in [("enter", "H"), ("enter", "left")] {
            let mut viewer = Viewer::files(&[("doc.md", text.clone())], WIDTH, HEIGHT);
            viewer.step(down);
            viewer.ok("view.goto", json!({"target": "link", "direction": "prev"}));
            let left = viewer.shot();
            assert!(top_is_cut(&left), "{left:#?}");
            viewer.keys(keys);
            assert_eq!(viewer.kind(), "text", "down {down}: {:#?}", viewer.shot());
            viewer.keys(back);
            assert_eq!(viewer.shot(), left, "down {down}, {keys} then {back}");
        }
    }
}

/// A file opened from the directory pane: Back comes to the place left.
#[test]
fn a_file_opened_from_the_directory_pane_and_back() {
    let mut viewer = Viewer::of(Kind::Text, &MIXED, 60, HEIGHT);
    viewer.walk(12, 0);
    let left = viewer.shot();
    let other = viewer.other.to_str().unwrap().to_owned();
    viewer.ok("pane.toggle", json!({"name": "dir"}));
    viewer.ok("doc.open", json!({ "path": other }));
    viewer.ok("pane.toggle", json!({"name": "dir"}));
    viewer.ok("nav.back", json!({}));
    viewer.ok("nav.back", json!({}));
    assert_eq!(viewer.shot(), left);
}

/// `nav.jump` by keys: Enter in the history pane.
#[test]
fn a_place_picked_in_the_history_pane() {
    let counts = MIXED.map(|n| n * 3);
    for down in [12, 13, 20] {
        let mut viewer = Viewer::of(Kind::Text, &counts, 60, HEIGHT);
        viewer.step(down);
        let left = viewer.shot();
        assert!(top_is_cut(&left), "{left:#?}");
        viewer.goto_other();
        viewer.ok("pane.toggle", json!({"name": "history"}));
        viewer.ok("pane.move", json!({"direction": "prev"}));
        viewer.ok("pane.pick", json!({}));
        let panes = viewer.ok("pane.list", json!({}));
        if panes["panes"]
            .as_array()
            .is_some_and(|panes| !panes.is_empty())
        {
            viewer.ok("pane.toggle", json!({"name": "history"}));
        }
        assert_eq!(viewer.shot(), left, "down {down}");
    }
}

/// One line of JSON whose formatted rows are all on source line 1.
fn json_line() -> String {
    let entries: Vec<String> = (0..40).map(|n| format!("\"01w{n:03}\":{n}")).collect();
    format!("{{{}}}\n", entries.join(","))
}

#[test]
fn one_line_of_json_shown_formatted() {
    for (down, up) in [(20, 0), (20, 3), (20, 6)] {
        for way in WAYS {
            let mut viewer = Viewer::files(&[("doc.json", json_line())], WIDTH, HEIGHT);
            let (left, back) =
                there_and_back(&mut viewer, way, |viewer| viewer.walk(down, up), |_| {});
            assert!(left.rows[0].contains("01w"), "not formatted: {left:#?}");
            assert_eq!(back, left, "{way:?}, walk {down} {up}");
        }
    }
}

/// Found by the review of search-place-mode-off: after `/` and Escape,
/// Back shows row 0 of one-line JSON.
#[test]
fn one_line_of_json_after_the_search_prompt_was_left() {
    let mut viewer = Viewer::files(&[("doc.json", json_line())], WIDTH, HEIGHT);
    viewer.walk(20, 3);
    viewer.keys("/");
    viewer.keys("esc");
    let left = viewer.shot();
    viewer.goto_other();
    viewer.ok("nav.back", json!({}));
    assert_eq!(viewer.shot(), left);
}

/// The character of the cursor mode, with nothing wrapped or scrolled.
#[test]
fn the_cursor_mode_is_entered_again_on_the_character_left() {
    for way in WAYS {
        let mut viewer = Viewer::of(Kind::Text, &[2, 2, 2], 40, HEIGHT);
        let (left, back) = there_and_back(
            &mut viewer,
            way,
            |viewer| {
                viewer.walk(1, 0);
                viewer.column(9);
            },
            |_| {},
        );
        assert_eq!(back, left, "{way:?}");
    }
}

// ----- a screen of another size

/// Leaves the place, makes the screen `size`, comes back, and says what
/// is wrong: the cursor's line (and character, in the cursor mode) is
/// the one left, on the screen, and the session has the same line.
fn after_resize(
    kind: Kind,
    counts: &[usize],
    start: (u16, u16),
    size: (u16, u16),
    go: impl Fn(&mut Viewer),
    col: Option<usize>,
    way: Way,
) -> Result<(), String> {
    let mut viewer = Viewer::of(kind, counts, start.0, start.1);
    let (left, back) = there_and_back(
        &mut viewer,
        way,
        |viewer| {
            go(viewer);
            if let Some(col) = col {
                viewer.column(col);
            }
        },
        |viewer| viewer.resize(size.0, size.1),
    );
    let rows = viewer.rows();
    let (_, session) = viewer.session_place();
    if back.line != left.line {
        return Err(format!("line {} instead of {}", back.line, left.line));
    }
    // A space that the line breaks at is not drawn: the cursor is on the
    // character after it.
    let shown = viewer.ok("doc.text", json!({}));
    let text = shown["text"].as_str().unwrap().as_bytes().to_vec();
    let next = left.offset.filter(|&at| {
        let at = usize::try_from(at).unwrap();
        text.get(at) == Some(&b' ')
    });
    if back.offset != left.offset && (next.is_none() || back.offset != next.map(|at| at + 1)) {
        return Err(format!(
            "character {:?} instead of {:?}",
            back.offset, left.offset
        ));
    }
    if back.cursor_row < 0 || back.cursor_row >= i64::try_from(rows).unwrap() {
        return Err(format!("the cursor is off the screen: {back:#?}"));
    }
    if session != back.line {
        return Err(format!(
            "the view has line {}, the session {session}",
            back.line
        ));
    }
    Ok(())
}

#[test]
fn on_a_screen_of_another_size_the_cursor_is_on_the_same_line() {
    let mut wrong = Vec::new();
    for kind in [Kind::Text, Kind::Results] {
        for size in [(20, 5), (20, 14), (12, 9), (45, 9), (45, 4)] {
            for walk in WALKS {
                for way in [Way::GotoBack, Way::GotoJump, Way::BackForward] {
                    for col in [None, Some(9)] {
                        // A list is stepped by entry: fewer steps reach
                        // the same part of it.
                        let go = |viewer: &mut Viewer| match kind {
                            Kind::Results => viewer.step(i64::try_from(walk.0 * 2 / 3).unwrap()),
                            _ => viewer.go(walk),
                        };
                        let got = after_resize(kind, &MIXED, (WIDTH, HEIGHT), size, go, col, way);
                        if let Err(why) = got {
                            wrong.push(format!(
                                "{kind:?} to {size:?}, walk {walk:?}, {col:?}, {way:?}: {why}"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ----- the file reloaded meanwhile

#[test]
fn after_a_reload_with_lines_added_above_back_is_on_the_same_text() {
    let mut wrong = Vec::new();
    for walk in WALKS {
        for col in [None, Some(9)] {
            for way in [Way::GotoBack, Way::GotoJump, Way::BackForward] {
                let mut viewer = Viewer::of(Kind::Text, &MIXED, WIDTH, HEIGHT);
                let added = format!("{}\n{}\n{}\n", words(90, 7), words(91, 1), words(92, 3));
                let (left, back) = there_and_back(
                    &mut viewer,
                    way,
                    |viewer| {
                        viewer.go(walk);
                        if let Some(col) = col {
                            viewer.column(col);
                        }
                    },
                    |viewer| {
                        let text = std::fs::read_to_string(&viewer.doc).unwrap();
                        std::fs::write(&viewer.doc, format!("{added}{text}")).unwrap();
                        let path = viewer.doc.to_str().unwrap().to_owned();
                        viewer.ok("doc.reload", json!({ "path": path }));
                    },
                );
                let offset = |offset: Option<u64>| offset.map(|at| at + added.len() as u64);
                let want = Shot {
                    line: left.line + 3,
                    offset: offset(left.offset),
                    ..left
                };
                if back != want {
                    wrong.push(format!(
                        "walk {walk:?}, {col:?}, {way:?}:\nwant {want:#?}\ngot {back:#?}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong[0]);
}

// ----- properties

fn counts() -> impl Strategy<Value = Vec<usize>> {
    prop::collection::vec(1usize..=12, 3..14)
}

fn kinds() -> impl Strategy<Value = Kind> {
    prop_oneof![Just(Kind::Text), Just(Kind::Markdown), Just(Kind::Results)]
}

fn ways() -> impl Strategy<Value = Way> {
    prop::sample::select(WAYS.to_vec())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// On a screen of the same size, the screen come back to is the one
    /// left.
    #[test]
    fn any_place_is_shown_as_it_was_left(
        kind in kinds(),
        counts in counts(),
        width in 20u16..45,
        height in 4u16..12,
        down in 0usize..40,
        up in 0usize..8,
        col in prop::option::of(0usize..20),
        way in ways(),
    ) {
        let mut viewer = Viewer::of(kind, &counts, width, height);
        let (left, back) = there_and_back(
            &mut viewer,
            way,
            |viewer| {
                viewer.walk(down, up);
                if let Some(col) = col {
                    viewer.column(col);
                }
            },
            |_| {},
        );
        prop_assert_eq!(back, left);
    }

    /// On a screen of another size, the cursor is on the line and the
    /// character left, on the screen, and the session has the same line.
    #[test]
    fn any_place_keeps_its_line_on_a_screen_of_another_size(
        kind in kinds(),
        counts in counts(),
        start in (20u16..45, 4u16..12),
        size in (12u16..60, 4u16..16),
        down in 0usize..40,
        up in 0usize..8,
        col in prop::option::of(0usize..20),
        way in ways(),
    ) {
        let go = |viewer: &mut Viewer| viewer.walk(down, up);
        let got = after_resize(kind, &counts, start, size, go, col, way);
        prop_assert_eq!(got, Ok(()));
    }
}
