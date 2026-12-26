//! What the less profile's keys for links and lists (P121) leave as it
//! was. Links are selected by the command here, which needs no key.

mod less_links_common;
mod no_watch;

use less_links_common::*;
use serde_json::json;

// ----- nothing to follow

#[test]
fn enter_in_plain_text_is_a_line_down_and_a_count_is_lines() {
    let (mut view, _tmp) = opened("plain.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n", "less");
    goes_down(&mut view, "enter");
    assert_eq!(at(&mut view).1, 2);
    assert_eq!(key(&mut view, "3 enter"), ["view.scroll count=3 unit=line"]);
    assert_eq!(at(&mut view).1, 5);
}

#[test]
fn enter_with_links_on_the_screen_and_none_selected_is_a_line_down() {
    let (mut view, _tmp) = less(THREE);
    goes_down(&mut view, "enter");
    assert_eq!(row(&mut view), 1);
    assert_eq!(key(&mut view, "2 enter"), ["view.scroll count=2 unit=line"]);
    assert_eq!(row(&mut view), 3);
}

#[test]
fn enter_on_a_notice_of_a_list_is_a_line_down() {
    let (mut view, _tmp) = opened("plain.txt", "nothing\n", "less");
    ok(&mut view, "sym.references", json!({"name": "nosuchname"}));
    assert_eq!(current(&mut view), "results");
    let error = dispatch(&mut view, "view.follow", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "view.no_link", "premise");
    goes_down(&mut view, "enter");
}

#[test]
fn enter_in_an_empty_directory_is_a_line_down() {
    let (mut view, tmp) = less(THREE);
    let empty = tmp.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    ok(&mut view, "doc.open", json!({ "path": empty }));
    goes_down(&mut view, "enter");
}

#[test]
fn a_link_selected_and_gone_at_a_reload_is_not_followed() {
    let (mut view, tmp) = less(THREE);
    select_link(&mut view);
    let path = tmp.path().join("start.md");
    std::fs::write(&path, "p0\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n").unwrap();
    ok(&mut view, "doc.reload", json!({ "path": path }));
    assert!(body(&mut view).contains("p0"), "premise: reloaded");
    goes_down(&mut view, "enter");
}

// ----- the keys that scroll

#[test]
fn j_e_space_and_f_scroll_a_list_and_open_nothing() {
    let text: String = (1..=30).map(|n| format!("x{n}\n")).collect();
    let (mut view, _tmp) = opened("lines.txt", &text, "less");
    key(&mut view, "& x enter");
    for (keys, ran, line) in [
        ("j", LINE_DOWN, 2),
        ("e", LINE_DOWN, 3),
        ("space", "view.scroll unit=page", 9),
        ("f", "view.scroll unit=page", 15),
    ] {
        assert_eq!(key(&mut view, keys), [ran], "{keys}");
        assert_eq!(at(&mut view), ("results".to_owned(), line), "{keys}");
    }
}

#[test]
fn j_e_space_and_f_scroll_with_a_link_selected() {
    for (keys, ran) in [
        ("j", LINE_DOWN),
        ("e", LINE_DOWN),
        ("space", "view.scroll unit=page"),
        ("f", "view.scroll unit=page"),
    ] {
        let (mut view, _tmp) = less(AT_THE_TOP);
        select_link(&mut view);
        let before = row(&mut view);
        assert_eq!(key(&mut view, keys), [ran], "{keys}");
        assert!(row(&mut view) > before, "{keys}");
    }
}

// ----- other contexts, with a link selected

#[test]
fn the_cursor_mode_has_its_enter_with_a_link_selected() {
    let (mut view, _tmp) = less(THREE);
    select_link(&mut view);
    ok(&mut view, "view.column", json!({"enabled": true}));
    let ran = key(&mut view, "enter");
    assert!(ran[0].starts_with("sel.yank target=selection"), "{ran:?}");
    assert_eq!(current(&mut view), "start.md");
}

#[test]
fn with_a_selection_enter_is_a_line_down_with_a_link_selected() {
    let (mut view, _tmp) = less(THREE);
    select_link(&mut view);
    select_text(&mut view, 7);
    goes_down(&mut view, "enter");
}

#[test]
fn the_record_view_steps_a_row_with_a_link_selected() {
    let in_record = || {
        let (mut view, tmp) = less("| a | b |\n|---|---|\n| [x](a.md) | 1 |\n| [y](b.md) | 2 |\n");
        select_link(&mut view);
        ok(&mut view, "view.record", json!({"enabled": true}));
        (view, tmp)
    };
    let (mut twin, _other) = in_record();
    ok(&mut twin, "view.follow", json!({}));
    let (mut view, _tmp) = in_record();
    assert_eq!(key(&mut view, "enter"), ["view.record_step"]);
    assert_eq!(current(&mut view), "start.md");
}

#[test]
fn a_focused_table_of_contents_and_directory_pane_keep_enter() {
    for (pane, ran) in [("toc", "pane.focus name=document"), ("dir", "dir.enter")] {
        let (mut view, _tmp) = less(&format!("# T\n\n{THREE}"));
        ok(
            &mut view,
            "pane.open",
            json!({"name": pane, "focus": false}),
        );
        select_link(&mut view);
        ok(&mut view, "pane.focus", json!({ "name": pane }));
        let got = key(&mut view, "enter");
        assert!(got[0].starts_with(ran), "{pane}: {got:?}");
    }
}

/// The less profile binds nothing in `results`, so the focused history
/// pane leaves `enter` to `document`: a line down, though the document
/// area shows a list.
#[test]
fn with_the_history_pane_focused_enter_opens_no_entry_of_the_list() {
    let (mut view, _tmp) = filtered("less");
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    assert_eq!(key(&mut view, "enter"), [LINE_DOWN]);
    assert_eq!(current(&mut view), "results");
}

#[test]
fn a_users_results_binding_is_the_history_panes_over_a_list_as_before() {
    for profile in ["less", "vi", "emacs"] {
        let (mut view, _tmp) = configured(
            LINES,
            profile,
            "[keys.results]\nenter = \"view.scroll unit=half_page\"\n",
        );
        ok(
            &mut view,
            "search.filter_lines",
            json!({"pattern": "x", "mode": "regex"}),
        );
        ok(&mut view, "pane.toggle", json!({"name": "history"}));
        assert_eq!(
            key(&mut view, "enter"),
            ["view.scroll unit=half_page"],
            "{profile}"
        );
    }
}

#[test]
fn the_help_keeps_enter_as_a_line_down_with_a_link_selected() {
    let in_help = || {
        let (mut view, tmp) = less(THREE);
        ok(&mut view, "help.open", json!({}));
        assert_eq!(current(&mut view), "help:keys");
        select_link(&mut view);
        (view, tmp)
    };
    let (mut twin, _other) = in_help();
    ok(&mut twin, "view.follow", json!({}));
    let (mut view, _tmp) = in_help();
    goes_down(&mut view, "enter");
}

#[test]
fn a_prompt_keeps_enter_with_a_link_selected() {
    let (mut view, _tmp) = less(THREE);
    select_link(&mut view);
    assert_eq!(
        key(&mut view, ": enter"),
        ["prompt.open kind=command", "prompt.accept"]
    );
    assert_eq!(current(&mut view), "start.md");
}

#[test]
fn open_hints_take_no_enter_with_a_link_selected() {
    let (mut view, _tmp) = less(THREE);
    select_link(&mut view);
    ok(&mut view, "hints.show", json!({}));
    assert_eq!(key(&mut view, "enter"), Vec::<String>::new());
    assert_eq!(current(&mut view), "start.md");
}

// ----- the vi and emacs profiles

#[test]
fn enter_follows_the_selected_link_in_vi_and_emacs_as_before() {
    for profile in ["vi", "emacs"] {
        let (mut view, _tmp) = opened("start.md", THREE, profile);
        assert_eq!(key(&mut view, "enter"), ["view.follow !view.no_link"]);
        follows(&mut view, "tab enter", "a.md");
    }
}

#[test]
fn enter_opens_the_entries_of_lists_in_vi_and_emacs_as_before() {
    for profile in ["vi", "emacs"] {
        let (mut view, _tmp) = filtered(profile);
        ok(&mut view, "view.cursor", json!({"line": 2}));
        follows(&mut view, "enter", "lines.txt");
        let (mut view, _tmp) = searched(profile);
        follows(&mut view, "enter", "m.rs");
        let (mut view, _tmp) = listing(profile);
        ok(&mut view, "view.cursor", json!({"line": 2}));
        follows(&mut view, "enter", "n.md");
    }
}

#[test]
fn a_users_enter_in_document_is_unchanged_in_vi_and_emacs() {
    for profile in ["vi", "emacs"] {
        let (mut view, _tmp) = configured(
            THREE,
            profile,
            "[keys.document]\nenter = \"view.scroll unit=line\"\n",
        );
        select_link(&mut view);
        goes_down(&mut view, "enter");
        let (mut view, _tmp) = configured(
            LINES,
            profile,
            "[keys.document]\nenter = \"view.scroll unit=line\"\n",
        );
        ok(
            &mut view,
            "search.filter_lines",
            json!({"pattern": "x", "mode": "regex"}),
        );
        goes_down(&mut view, "enter");
    }
}
