//! A formula within a line whose picture has no place there, since it is wider
//! than the line or not one row high (markdown 6, room-in-a-line): it is its
//! source in every way, for the selection, the search, the clicks and the
//! motions, as in a viewer that has no picture of it.

mod draw_common;
mod drawn_copy_common;
mod inline_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::{pictured, put};
use inline_common::*;
use mouse_select_common::{copied, sel_range};
use pathlamp_tui::EventLoop;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

/// Letters alone, which get no colours from a job.
const TEXT: &str = "Of $wide it$ and $high it$ here\n\n# So $wide it$ is\n";

const SIZE: (u16, u16) = (40, 14);

/// A viewer with the pictures and one without.
fn both() -> [Viewer; 2] {
    both_of(TEXT)
}

fn both_of(text: &str) -> [Viewer; 2] {
    let given = Pictures::default();
    given.put(&in_line("x + y"), (4, 1));
    given.put(&in_line("wide it"), (41, 1));
    given.put(&in_line("high it"), (4, 2));
    [given, Pictures::default()].map(|given| pictured(text, SIZE, &given))
}

/// What the reader sees and has: the rows, how each cell looks, and the
/// selection.
fn seen(view: &mut EventLoop) -> (Vec<String>, String, Option<(usize, usize)>) {
    settle(view);
    let cells = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    let looks = cells.map(|(x, y)| format!("{:?}", view.front_end().style_at(x, y)));
    let looks = looks.collect::<Vec<_>>().join("\n");
    assert_eq!(pictures_on(view), []);
    (body(view), looks, sel_range(view))
}

#[track_caller]
fn assert_alike(viewers: &mut [Viewer; 2], what: &str) {
    let [with, without] = viewers.each_mut().map(|v| seen(&mut v.view));
    assert_eq!(with.0, without.0, "{what}: the rows");
    assert_eq!(with.2, without.2, "{what}: the selection");
    let looks = with.1.lines().zip(without.1.lines()).enumerate();
    let other = looks.filter(|(_, (is, want))| is != want);
    let width = usize::from(SIZE.0);
    let other: Vec<_> = other.map(|(n, _)| (n % width, n / width)).collect();
    assert_eq!(other, [], "{what}: the cells of another look");
}

#[test]
fn a_selection_has_as_much_of_it_as_the_reader_says() {
    let mut viewers = both();
    assert_alike(&mut viewers, "the premise");
    for from in 0..TEXT.len() {
        for v in &mut viewers {
            mouse_select_common::set(&mut v.view, from, (from + 3).min(TEXT.len()));
        }
        assert_alike(&mut viewers, &format!("from {from}"));
    }
    let at = place(TEXT, "high").start;
    for (mode, copy) in [("char", "h"), ("line", TEXT.lines().next().unwrap())] {
        for v in &mut viewers {
            ok(&mut v.view, "sel.clear", json!({}));
            put(v, line_and_col(TEXT, at));
            ok(&mut v.view, "sel.start", json!({"mode": mode}));
        }
        assert_alike(&mut viewers, mode);
        key(&mut viewers[0].view, "y");
        assert_eq!(copied().pop().unwrap().trim_end(), copy, "{mode}");
        key(&mut viewers[1].view, "y");
    }
}

#[test]
fn a_search_marks_its_text_and_opens_nothing() {
    for pattern in ["high", "wide", "it"] {
        let mut viewers = both();
        for (method, params) in [
            ("search.start", json!({"pattern": pattern})),
            ("search.accept", json!({})),
            ("search.next", json!({})),
            ("search.clear", json!({})),
        ] {
            for v in &mut viewers {
                ok(&mut v.view, method, params.clone());
            }
            assert_alike(&mut viewers, &format!("{pattern}, {method}"));
        }
    }
}

#[test]
fn a_click_and_a_motion_are_on_its_characters() {
    let mut viewers = both();
    let goto = |target: &str| json!({"target": target, "direction": "next"});
    for x in 1..=30 {
        for v in &mut viewers {
            ok(&mut v.view, "view.column", json!({"enabled": true}));
        }
        for count in 1..=3 {
            for v in &mut viewers {
                v.view
                    .front_end_mut()
                    .advance_clock(MULTI_CLICK_INTERVAL * 2);
                for _ in 0..count {
                    click(&mut v.view, x, 2);
                }
            }
            assert_alike(&mut viewers, &format!("{count} clicks at {x}"));
            for v in &mut viewers {
                ok(&mut v.view, "sel.clear", json!({}));
            }
        }
        for target in ["char", "word", "word_end"] {
            for v in &mut viewers {
                ok(&mut v.view, "view.goto", goto(target));
            }
            assert_alike(&mut viewers, &format!("{target} from {x}"));
        }
    }
}

/// The record of a row shows the source of a formula that has its picture in
/// the table, which is laid out still.
#[test]
fn in_a_record_a_selection_has_characters_of_it() {
    let text = "| so $x + y$ | b |\n|---|---|\n| d $x + y$ here | c |\n";
    let mut viewers = both_of(text);
    for v in &mut viewers {
        put(v, (3, 3));
        ok(&mut v.view, "view.record", json!({"enabled": true}));
    }
    assert_alike(&mut viewers, "the premise");
    for step in [
        "v", "l", "l", "l", "l", "h", "w", "y", "w", "v", "e", "y", "V", "y",
    ] {
        for v in &mut viewers {
            key(&mut v.view, step);
        }
        assert_alike(&mut viewers, step);
    }
    let start = text.rfind('$').unwrap() - 6;
    for from in start..start + 8 {
        for v in &mut viewers {
            mouse_select_common::set(&mut v.view, from, from + 2);
        }
        assert_alike(&mut viewers, &format!("from {from}"));
    }
}
