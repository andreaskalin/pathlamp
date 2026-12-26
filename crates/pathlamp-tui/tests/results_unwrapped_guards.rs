//! Guards for cutting the rows of a results document: what starts
//! wrapped, and what `view.wrap` leaves as it was.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;
mod results_unwrapped_common;

use pathlamp_tui::EventLoop;
use results_unwrapped_common::*;
use serde_json::json;

fn option_off(view: &mut EventLoop) {
    ok(
        view,
        "config.set",
        json!({ "name": "view.wrap", "value": false }),
    );
}

/// Whether some row goes on with the words of the one above, as a long
/// entry that wraps does.
fn wraps(view: &mut EventLoop) -> bool {
    body(view).iter().any(|row| row.starts_with("foxtrot"))
}

#[test]
fn a_list_starts_wrapped_also_with_the_option_false() {
    let (mut view, _dir) = selecting(&text(), "lines.txt", WIDTH, HEIGHT);
    option_off(&mut view);
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": PATTERN, "mode": "regex" }),
    );
    assert!(wraps(&mut view), "{:#?}", body(&mut view));

    let (mut view, _dir) = tree_listed();
    option_off(&mut view);
    assert!(wraps(&mut view), "{:#?}", body(&mut view));
}

#[test]
fn a_new_list_starts_wrapped_after_one_was_asked_to_be_cut() {
    let (mut view, _dir) = listed();
    ok(&mut view, "view.wrap", json!({ "enabled": false }));
    ok(&mut view, "nav.back", json!({}));
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": "zz", "mode": "regex" }),
    );
    assert!(wraps(&mut view), "{:#?}", body(&mut view));
}

#[test]
fn a_text_document_is_cut_scrolled_and_wrapped_as_before() {
    let long = format!("zz {LONG}");
    let (mut view, _dir) = selecting(&format!("one\n{long}\n"), "a.txt", WIDTH, HEIGHT);
    let wrapped = body(&mut view);
    assert_eq!(wrapped[1], &long[..WIDTH.into()]);

    cut(&mut view);
    scroll_to(&mut view, 20);
    let lines = ["one".to_owned(), long];
    assert_eq!(body(&mut view), shown(&lines, 20));

    let answer = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(answer, document(true));
    assert_eq!(body(&mut view), wrapped);
}

#[test]
fn a_rendered_markdown_document_is_as_before() {
    let (mut view, _dir) = selecting(&format!("# T\n\nzz {LONG}\n"), "a.md", WIDTH, HEIGHT);
    let before = body(&mut view);
    let answer = ok(&mut view, "view.wrap", json!({ "enabled": false }));
    assert_eq!(answer, document(false));
    assert_eq!(body(&mut view), before);
}

#[test]
fn a_directory_starts_cut_whatever_the_option_says() {
    let name = "a-very-long-name-of-a-file-that-does-not-fit-the-view.txt";
    let dir = project();
    std::fs::write(dir.path().join(name), "x\n").unwrap();
    let mut view = selecting_path(dir.path(), WIDTH, HEIGHT);
    let cut_rows = body(&mut view);
    assert!(
        cut_rows.iter().all(|row| !row.contains(name)),
        "{cut_rows:#?}"
    );

    let answer = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(answer, document(true));
    assert_ne!(body(&mut view), cut_rows);
    let answer = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(answer, document(false));
    assert_eq!(body(&mut view), cut_rows);
}

/// The directory pane, 32 columns of 100, beside a list.
#[test]
fn view_wrap_on_a_list_leaves_the_directory_pane_as_it_was() {
    let name = "a-very-long-name-of-a-file-that-does-not-fit-the-pane.txt";
    let (mut view, dir) = selecting(&text(), "lines.txt", 100, HEIGHT);
    std::fs::write(dir.path().join(name), "x\n").unwrap();
    ok(&mut view, "pane.toggle", json!({ "name": "dir" }));
    ok(&mut view, "pane.focus", json!({ "name": "document" }));
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": PATTERN, "mode": "regex" }),
    );
    let pane = |view: &mut EventLoop| -> Vec<String> {
        body(view)
            .iter()
            .map(|row| {
                row.chars()
                    .take(31)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    };
    let before = pane(&mut view);
    assert!(
        before.iter().any(|row| row.contains("a-very")),
        "{before:#?}"
    );

    for enabled in [false, true] {
        ok(&mut view, "view.wrap", json!({ "enabled": enabled }));
        assert_eq!(pane(&mut view), before, "enabled={enabled}");
    }
}
