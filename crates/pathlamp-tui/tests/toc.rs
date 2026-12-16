//! The table of contents pane: its entries, following the reading
//! position, selecting, and `toc.collapse` and `toc.expand`.
//!
//! The viewer is 80 columns by 14 rows; the pane takes the first 32
//! columns, 31 of them for entries.

use std::path::PathBuf;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const DOC: &str = "\
# One

intro

## Two

two text

### Three

three text

### Three B

three b text

## Four

four text

# Five

five text

#### Six

six text
";

/// The source line the first paragraph under `# Five` is on.
const FIVE_TEXT: u64 = 21;
/// The source line of the paragraph under `### Three`.
const THREE_TEXT: u64 = 10;

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn temp_file(text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-toc-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join("doc.md");
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

fn viewing_with(text: &str, glyphs: Glyphs) -> (EventLoop, tempfile::TempDir) {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 80,
        height: 15,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    let (tmp, path) = temp_file(text);
    event_loop.open(path.to_str().unwrap(), glyphs).unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

fn viewing() -> (EventLoop, tempfile::TempDir) {
    viewing_with(DOC, Glyphs::Unicode)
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

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The pane's entries: the first 31 columns of each document row below
/// the title (below the breadcrumbs bar), trailing blanks trimmed, and
/// no empty rows.
fn entries(view: &mut EventLoop) -> Vec<String> {
    screen(view)
        .iter()
        .skip(2)
        .take(12)
        .map(|row| {
            let pane: String = row.chars().take(31).collect();
            pane.trim_end().to_owned()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

/// The pane's columns of the whole screen, for snapshots: the
/// breadcrumbs bar and the status line hold a path.
fn pane_text(view: &mut EventLoop) -> String {
    screen(view)
        .iter()
        .skip(1)
        .take(13)
        .map(|row| {
            let pane: String = row.chars().take(31).collect();
            pane.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn selected(view: &mut EventLoop) -> Vec<String> {
    entries(view)
        .into_iter()
        .filter(|row| row.starts_with('>'))
        .collect()
}

fn open_toc(view: &mut EventLoop) {
    ok(view, "pane.toggle", json!({"name": "toc"}));
}

#[test]
fn the_pane_lists_every_heading_indented_by_level() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    insta::assert_snapshot!("all_headings", pane_text(&mut view));
}

#[test]
fn the_pane_lists_the_headings_with_ascii_glyphs() {
    let (mut view, _tmp) = viewing_with(DOC, Glyphs::Ascii);
    open_toc(&mut view);
    insta::assert_snapshot!("all_headings_ascii", pane_text(&mut view));
}

#[test]
fn a_document_without_headings_has_an_empty_pane() {
    let (mut view, _tmp) = viewing_with("just text\n", Glyphs::Unicode);
    open_toc(&mut view);
    assert!(entries(&mut view).is_empty());
    assert!(selected(&mut view).is_empty());
}

#[test]
fn the_selection_follows_the_cursor_without_any_toc_command() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    assert_eq!(selected(&mut view), [">▼ One"]);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": THREE_TEXT}),
    );
    assert_eq!(selected(&mut view), [">      Three"]);
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    assert_eq!(selected(&mut view), [">        Six"]);
    ok(&mut view, "view.goto", json!({"target": "top"}));
    assert_eq!(selected(&mut view), [">▼ One"]);
}

#[test]
fn the_selection_follows_while_the_pane_is_closed_and_opened() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": FIVE_TEXT}),
    );
    open_toc(&mut view);
    assert_eq!(selected(&mut view), [">▼ Five"]);
}

#[test]
fn enter_in_the_focused_pane_confirms_the_heading_view_goto_moved_to() {
    let (mut reference, _tmp) = viewing();
    ok(
        &mut reference,
        "view.goto",
        json!({"target": "heading", "direction": "next", "count": 2}),
    );
    let expected = ok(&mut reference, "view.info", json!({}));

    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    ok(&mut view, "keys.feed", json!({"keys": "j j enter"}));
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(info["top"], expected["top"]);
    assert_eq!(info["cursor"], expected["cursor"]);
    assert_eq!(selected(&mut view), [">      Three"]);
    assert_eq!(ok(&mut view, "pane.list", json!({}))["focus"], "document");
}

#[test]
fn collapsing_hides_the_descendants_and_expanding_restores_them() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    let before = screen(&mut view);
    let revision = |view: &mut EventLoop| ok(view, "doc.info", json!({}))["revision"].clone();
    let read = revision(&mut view);
    ok(&mut view, "toc.collapse", json!({"slug": "two"}));
    insta::assert_snapshot!("two_collapsed", pane_text(&mut view));
    assert!(!entries(&mut view).iter().any(|e| e.contains("Three")));
    ok(&mut view, "toc.expand", json!({"slug": "two"}));
    // The revision says whether the file watcher reloaded the document
    // in between, having reported its own writing late.
    assert_eq!(
        screen(&mut view),
        before,
        "the document's revision was {read} and is {}",
        revision(&mut view)
    );
}

#[test]
fn collapse_without_a_slug_takes_the_selected_heading() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    ok(&mut view, "toc.collapse", json!({}));
    let rows = entries(&mut view);
    assert_eq!(rows[0], ">▶ One");
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows[1].ends_with("Five"));
    assert!(rows[2].ends_with("Six"));
    ok(&mut view, "toc.expand", json!({}));
    assert_eq!(entries(&mut view).len(), 7);
}

#[test]
fn a_selection_inside_a_collapsed_heading_shows_on_the_heading() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": THREE_TEXT}),
    );
    ok(&mut view, "toc.collapse", json!({"slug": "one"}));
    assert_eq!(selected(&mut view), [">▶ One"]);
}

#[test]
fn collapsing_a_heading_without_children_changes_nothing() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    let before = screen(&mut view);
    ok(&mut view, "toc.collapse", json!({"slug": "four"}));
    assert_eq!(screen(&mut view), before);
}

#[test]
fn collapsing_does_not_change_the_document() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    let outline = ok(&mut view, "doc.outline", json!({}));
    let info = ok(&mut view, "view.info", json!({}));
    ok(&mut view, "toc.collapse", json!({"slug": "one"}));
    assert_eq!(ok(&mut view, "doc.outline", json!({})), outline);
    assert_eq!(ok(&mut view, "view.info", json!({})), info);
}

#[test]
fn closing_and_reopening_the_pane_keeps_what_is_collapsed() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    ok(&mut view, "toc.collapse", json!({"slug": "two"}));
    let collapsed = screen(&mut view);
    open_toc(&mut view);
    assert_eq!(ok(&mut view, "pane.list", json!({}))["panes"], json!([]));
    open_toc(&mut view);
    assert_eq!(screen(&mut view), collapsed);
}

#[test]
fn an_unknown_slug_is_an_error() {
    let (mut view, _tmp) = viewing();
    for method in ["toc.collapse", "toc.expand"] {
        let error = dispatch(&mut view, method, json!({"slug": "nope"})).unwrap_err();
        assert_eq!(error["code"], 1001, "{error}");
        assert_eq!(error["data"]["kind"], "toc.unknown_heading", "{error}");
    }
}

#[test]
fn with_no_heading_selected_a_default_target_is_an_error() {
    let (mut view, _tmp) = viewing_with("text\n\n# Late\n", Glyphs::Unicode);
    let error = dispatch(&mut view, "toc.collapse", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "toc.no_heading", "{error}");
}

#[test]
fn the_collapse_keys_of_the_pane_run_the_commands() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    ok(&mut view, "keys.feed", json!({"keys": "h"}));
    assert_eq!(entries(&mut view)[0], ">▶ One");
    ok(&mut view, "keys.feed", json!({"keys": "l"}));
    assert_eq!(entries(&mut view).len(), 7);
}

#[test]
fn the_collapse_state_is_kept_per_document() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    ok(&mut view, "toc.collapse", json!({"slug": "one"}));
    let first = ok(&mut view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let (_tmp, other) = temp_file(DOC);
    ok(
        &mut view,
        "doc.open",
        json!({"path": other.to_str().unwrap()}),
    );
    assert_eq!(entries(&mut view).len(), 7, "a document of its own");
    ok(&mut view, "doc.open", json!({"path": first}));
    assert_eq!(entries(&mut view).len(), 3, "back on the first");
}

fn feed(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({ "keys": keys }));
}

fn listed(view: &mut EventLoop) -> Value {
    ok(view, "pane.list", json!({}))
}

#[test]
fn capital_t_opens_the_toc_without_focus_and_leaves_it_open() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    for _ in 0..2 {
        feed(&mut view, "T");
        let panes = listed(&mut view);
        assert_eq!(panes["panes"][0]["name"], "toc");
        assert_eq!(panes["panes"].as_array().unwrap().len(), 1);
        assert_eq!(panes["focus"], "document");
    }
}

#[test]
fn esc_in_the_focused_toc_leaves_focus_on_the_document_with_the_pane_open() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    feed(&mut view, "t");
    assert_eq!(listed(&mut view)["focus"], "toc");
    feed(&mut view, "esc");
    let panes = listed(&mut view);
    assert_eq!(panes["focus"], "document");
    assert_eq!(panes["panes"][0]["name"], "toc");
}

/// The cells of the pane's row that lists `text`: the whole screen row.
fn pane_row_of(screen: &pathlamp_tui::Screen, text: &str) -> Option<u16> {
    (1..14).find(|&y| {
        let row: String = (0..31).map(|x| screen.buffer[(x, y)].symbol()).collect();
        row.trim_end().ends_with(text)
    })
}

fn rendered(view: &mut EventLoop) -> pathlamp_tui::Screen {
    pathlamp_tui::view::render_screen(
        view.view_mut(),
        Size {
            width: 80,
            height: 15,
        },
    )
}

#[test]
fn the_unicode_glyphs_are_the_text_presentation_arrows() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    let rows = entries(&mut view);
    assert_eq!(rows[0], ">▼ One");
    ok(&mut view, "toc.collapse", json!({"slug": "one"}));
    let rows = entries(&mut view);
    assert_eq!(rows[0], ">▶ One");
    let all = screen(&mut view).join("\n");
    assert!(!all.contains('\u{fe0f}'), "no emoji presentation selector");
}

#[test]
fn an_entry_is_in_the_style_of_its_headings_level() {
    let (mut view, _tmp) = viewing();
    open_toc(&mut view);
    let screen = rendered(&mut view);
    let fg = |text: &str| {
        let y = pane_row_of(&screen, text).unwrap_or_else(|| panic!("no row for {text}"));
        let x = (0..31)
            .find(|&x| screen.buffer[(x, y)].symbol() == text.chars().next().unwrap().to_string())
            .unwrap();
        screen.buffer[(x, y)].fg
    };
    let doc_fg = |text: &str| {
        let (x, y) = (32..80)
            .flat_map(|x| (1..14).map(move |y| (x, y)))
            .find(|&(x, y)| {
                let row: String = (x..x + 3)
                    .filter(|&c| c < 80)
                    .map(|c| screen.buffer[(c, y)].symbol())
                    .collect();
                row == text
            })
            .unwrap_or_else(|| panic!("no document row for {text}"));
        screen.buffer[(x, y)].fg
    };
    let two = fg("Two");
    assert_eq!(two, fg("Four"), "both are level 2");
    assert_ne!(two, fg("One"), "level 1 has another colour in `dark`");
    assert_ne!(two, fg("Three"), "level 3 has another colour in `dark`");
    assert_ne!(two, ratatui::style::Color::Reset, "heading.2 has a colour");
    assert_eq!(two, doc_fg("Two"), "as the document draws the heading");
}

#[test]
fn a_heading_cut_at_the_edge_ends_in_an_ellipsis() {
    let text = "# A heading that is a good deal longer than the pane is wide\n\ntext\n";
    for (glyphs, end) in [(Glyphs::Unicode, "…"), (Glyphs::Ascii, "...")] {
        let (mut view, _tmp) = viewing_with(text, glyphs);
        open_toc(&mut view);
        let row = entries(&mut view).remove(0);
        // 31 columns: the marker, the blank fold column, the text.
        assert_eq!(row.chars().count(), 31, "{glyphs:?}: {row}");
        assert!(row.ends_with(end), "{glyphs:?}: {row}");
    }
}
