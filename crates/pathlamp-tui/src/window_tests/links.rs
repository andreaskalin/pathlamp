//! Links and headings in a long markdown document, on a window: 5 000
//! headings, each with a paragraph, and a link in every tenth paragraph.
//! `hints.show` offers hints for the visible links only, a link focused
//! ten screens down keeps the window bounded, and the TOC pane's entry
//! for the last heading shows that heading; the window is within the
//! bound after each.
//!
//! Section `i` is source lines `4i - 3` (`## Section i`) to `4i` (blank),
//! its paragraph line `4i - 1`; the paragraph of every tenth section
//! ends with `[link i](target-i.md)`. Links are forty source lines apart,
//! more than a screen of [`SIZE`] holds, so a screen shows one link at
//! most.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::json;
use tempfile::TempDir;

use super::{
    EventLoop, SIZE, assert_bounded, cursor_line, dispatch, feed, ok, rows, temp_file, viewing,
};
use crate::front_end::Viewing;

/// The headings of the document.
const HEADINGS: usize = 5_000;

/// The document: [`HEADINGS`] sections as the module documentation says.
fn document() -> (TempDir, PathBuf) {
    let mut text = String::new();
    for i in 1..=HEADINGS {
        text.push_str(&format!("## Section {i}\n\nParagraph {i} of the document"));
        if i % 10 == 0 {
            text.push_str(&format!(" with [link {i}](target-{i}.md)"));
        }
        text.push_str(".\n\n");
    }
    temp_file("headings.md", &text)
}

/// The source line of section `i`'s paragraph.
fn paragraph(i: usize) -> usize {
    4 * i - 1
}

/// The numbers of the links whose text the screen shows.
fn links_on_screen(view: &mut EventLoop) -> BTreeSet<usize> {
    let shown = rows(view);
    shown[1..shown.len() - 1]
        .iter()
        .flat_map(|row| {
            row.match_indices("link ")
                .filter_map(|(at, _)| {
                    let digits: String = row[at + 5..]
                        .chars()
                        .take_while(char::is_ascii_digit)
                        .collect();
                    digits.parse().ok()
                })
                .collect::<Vec<usize>>()
        })
        .collect()
}

#[test]
fn hints_are_offered_for_the_visible_links_only() {
    let (_tmp, document_path) = document();
    let (mut view, _) = viewing(&document_path, SIZE, false);
    assert_bounded(&mut view, SIZE.height, "the first frame");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": paragraph(1_000)}),
    );
    assert_bounded(&mut view, SIZE.height, "view.goto to section 1000");
    let visible = links_on_screen(&mut view);
    assert_eq!(visible, BTreeSet::from([1_000]), "the link on the screen");
    let shown = ok(&mut view, "hints.show", json!({}));
    let targets: BTreeSet<String> = shown["labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|label| label["target"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        targets,
        BTreeSet::from(["target-1000.md".to_owned()]),
        "hints only for the visible link: {shown}"
    );
    assert_bounded(&mut view, SIZE.height, "hints.show");
    ok(&mut view, "hints.cancel", json!({}));
    assert_bounded(&mut view, SIZE.height, "hints.cancel");
}

#[test]
fn a_link_focused_ten_screens_down_keeps_the_window_bounded() {
    let (_tmp, document_path) = document();
    let (mut view, _) = viewing(&document_path, SIZE, false);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "page", "count": 10}),
    );
    assert_bounded(&mut view, SIZE.height, "ten screens down");
    // On by half a screen at a time to the first screen with a link.
    let mut visible = links_on_screen(&mut view);
    for _ in 0..8 {
        if !visible.is_empty() {
            break;
        }
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "half_page", "count": 1}),
        );
        assert_bounded(&mut view, SIZE.height, "on by half a screen");
        visible = links_on_screen(&mut view);
    }
    let Some(&link) = visible.iter().next() else {
        panic!(
            "a link is on the screen ten screens down: {:#?}",
            rows(&mut view)
        );
    };
    ok(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    assert_eq!(
        cursor_line(&mut view),
        Some(paragraph(link) as u64),
        "the cursor is on the focused link's line"
    );
    assert!(
        view.view_mut().area().focus.is_some(),
        "link {link} is focused"
    );
    assert_bounded(&mut view, SIZE.height, "view.goto target=link");
    // A scroll by the wheel that keeps the link's line in the window keeps
    // the focus.
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 1, "keep_selection": true}),
    );
    assert!(
        view.view_mut().area().focus.is_some(),
        "link {link} is still focused after a line's scroll"
    );
    assert_bounded(
        &mut view,
        SIZE.height,
        "a line's scroll with a link focused",
    );
}

#[test]
fn the_toc_entry_for_the_last_heading_shows_that_heading() {
    let (_tmp, document_path) = document();
    let (mut view, _) = viewing(&document_path, SIZE, false);
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    assert_bounded(&mut view, SIZE.height, "pane.open name=toc");
    // In the focused pane `G` moves to the last heading, `enter` picks it.
    feed(&mut view, "G");
    assert_bounded(&mut view, SIZE.height, "G in the TOC");
    let last = format!("Section {HEADINGS}");
    let shown = rows(&mut view);
    assert!(
        shown
            .iter()
            .any(|row| row.starts_with('>') && row.contains(&last)),
        "the TOC's entry for the last heading is selected: {shown:#?}"
    );
    feed(&mut view, "enter");
    let cursor = cursor_line(&mut view).unwrap();
    assert!(
        cursor >= 4 * HEADINGS as u64 - 3,
        "the cursor is in the last section: line {cursor}"
    );
    let shown = rows(&mut view);
    let heading = format!("## {last}");
    assert!(
        shown.iter().any(|row| row
            .split_once('│')
            .is_some_and(|(_, document)| document.contains(&heading))),
        "the document shows the last heading: {shown:#?}"
    );
    assert_bounded(&mut view, SIZE.height, "the TOC's entry picked");
    let _ = dispatch(&mut view, "pane.close", json!({"name": "toc"}));
    assert_bounded(&mut view, SIZE.height, "pane.close");
}
