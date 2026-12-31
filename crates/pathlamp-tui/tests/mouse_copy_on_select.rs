//! Selecting with the mouse copies only when asked to: a drag selects
//! and the release leaves the selection standing. With
//! `tui.copy_on_select` off (the default) the release copies nothing
//! and `y` does; with it on the release copies by what `sel.yank
//! target=selection` does and the selection stays.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::json;

const WORDS: &str = "alpha beta gamma delta\nsecond line here\nthird line ends\n";

/// Whether the key context is `select`: `esc` is `sel.clear` there. It
/// ends the selection, so this is asked last.
fn in_select_context(view: &mut EventLoop) -> bool {
    let fed = ok(view, "keys.feed", json!({"keys": "esc"}));
    fed["dispatched"][0]["command"] == "sel.clear"
}

fn dragged() -> (EventLoop, Cell, Cell, tempfile::TempDir) {
    let (mut view, tmp) = selecting_wide(WORDS, "doc.txt");
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "gamma", 0);
    (view, from, to, tmp)
}

#[test]
fn by_default_a_release_after_a_drag_leaves_the_selection_and_copies_nothing() {
    let (mut view, from, to, _tmp) = dragged();

    drag(&mut view, from, to);

    assert_eq!(selected(&mut view).as_deref(), Some("beta g"));
    assert!(copied().is_empty(), "{:?}", copied());
    assert!(in_select_context(&mut view));
}

#[test]
fn y_copies_the_dragged_selection_once_and_ends_it() {
    let (mut view, from, to, _tmp) = dragged();
    drag(&mut view, from, to);

    key(&mut view, "y");

    assert_eq!(copied(), ["beta g"]);
    assert_eq!(selected(&mut view), None);
    assert!(!in_select_context(&mut view));
}

#[test]
fn esc_ends_the_dragged_selection_and_copies_nothing() {
    let (mut view, from, to, _tmp) = dragged();
    drag(&mut view, from, to);

    key(&mut view, "esc");

    assert_eq!(selected(&mut view), None);
    assert!(copied().is_empty());
}

#[test]
fn a_click_ends_the_dragged_selection_and_copies_nothing() {
    let (mut view, from, to, _tmp) = dragged();
    focus_lost(&mut view);
    drag(&mut view, from, to);

    click(&mut view, 5, 6);

    assert_eq!(selected(&mut view), None);
    assert!(copied().is_empty());
}

#[test]
fn with_the_option_on_the_release_copies_once_says_how_much_and_keeps_the_selection() {
    let (mut view, from, to, _tmp) = dragged();
    copy_on_select(&mut view, true);

    drag(&mut view, from, to);

    assert_eq!(copied(), ["beta g"]);
    assert_eq!(selected(&mut view).as_deref(), Some("beta g"));
    assert!(
        status(&mut view).contains("copied 6 bytes"),
        "{}",
        status(&mut view)
    );
    assert!(in_select_context(&mut view));
}

#[test]
fn toggling_the_option_changes_what_the_next_release_does() {
    let (mut view, from, to, _tmp) = dragged();
    let gamma = cell_of(&mut view, "delta", 0);
    drag(&mut view, from, to);
    assert!(copied().is_empty());

    toggle(&mut view, "tui.copy_on_select");
    drag(&mut view, from, gamma);
    assert_eq!(copied(), ["beta gamma d"]);

    toggle(&mut view, "tui.copy_on_select");
    drag(&mut view, from, to);
    assert_eq!(copied(), ["beta gamma d"]);
    assert_eq!(selected(&mut view).as_deref(), Some("beta g"));
}

#[test]
fn the_option_is_listed_with_its_description_and_default() {
    let (mut view, _, _, _tmp) = dragged();
    let listed = ok(&mut view, "config.list", json!({}));
    let option = listed["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "tui.copy_on_select")
        .unwrap_or_else(|| panic!("not listed: {listed}"));
    assert_eq!(option["default"], json!(false));
    assert_eq!(option["value"], json!(false));
    assert!(!option["description"].as_str().unwrap().is_empty());
}

#[test]
fn a_second_drag_replaces_a_standing_selection_and_copies_nothing_by_default() {
    let (mut view, from, to, _tmp) = dragged();
    let alpha = cell_of(&mut view, "alpha", 0);
    drag(&mut view, from, to);

    drag(&mut view, alpha, from);

    assert_eq!(selected(&mut view).as_deref(), Some("alpha b"));
    assert!(copied().is_empty());
}

#[test]
fn a_refused_copy_with_the_option_on_leaves_the_selection() {
    let (mut view, from, to, _tmp) = dragged();
    copy_on_select(&mut view, true);
    refuse_copies(true);

    drag(&mut view, from, to);

    assert!(copied().is_empty());
    assert_eq!(selected(&mut view).as_deref(), Some("beta g"));
    assert!(in_select_context(&mut view));
}

#[derive(Debug, Clone)]
enum Op {
    Drag(Cell, Cell),
    Click(u16, u16),
    Y,
    Esc,
}

fn cell() -> impl Strategy<Value = Cell> {
    (1u16..=40, 2u16..=5)
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => (cell(), cell()).prop_map(|(a, b)| Op::Drag(a, b)),
        2 => cell().prop_map(|(c, r)| Op::Click(c, r)),
        3 => Just(Op::Y),
        2 => Just(Op::Esc),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn with_the_option_off_only_a_y_with_a_selection_standing_copies_and_it_copies_what_sel_get_returned(
        ops in prop::collection::vec(op(), 0..30),
    ) {
        let (mut view, _tmp) = selecting(WORDS, "doc.txt", 40, 12);
        for op in ops {
            let before = copied().len();
            let standing = selected(&mut view);
            match op {
                Op::Drag(from, to) => drag(&mut view, from, to),
                Op::Click(col, row) => click(&mut view, col, row),
                Op::Y => key(&mut view, "y"),
                Op::Esc => key(&mut view, "esc"),
            }
            let after = copied();
            match (&op, standing) {
                (Op::Y, Some(text)) => {
                    prop_assert_eq!(&after[before..], &[text][..]);
                }
                _ => prop_assert_eq!(after.len(), before, "{:?} copied", op),
            }
        }
    }
}
