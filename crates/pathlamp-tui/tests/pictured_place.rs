//! The place on a formula shown as its picture (markdown 6,
//! room-for-pictures): over a reload the cursor keeps its row of the picture,
//! and what a search has opened stays open, as the same kind of block; a
//! clear puts the picture where the source was.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::{EventLoop, Size, Viewing};
use serde_json::json;

const TEX: &str = "Alpha + Beta";
const NEW: &str = "Alpha - Beta";

fn text(formula: &str) -> String {
    format!("{}{formula}\n\n{}", paragraphs(0..12), paragraphs(12..30))
}

fn shown(text: &str, pictures: &Pictures) -> Viewer {
    let setup = Setup {
        size: Size {
            width: 60,
            height: 20,
        },
        pictures: Some(pictures.clone()),
        ..Setup::default()
    };
    let mut v = viewer(text, setup);
    settle(&mut v.view);
    v
}

/// The row of the screen the cursor is on, counted from the first row of the
/// only picture, which is on the screen, and that row itself.
fn row_in_picture(view: &mut EventLoop) -> (u64, u64) {
    let picture = nth_picture(view, 0);
    let row = screen_row(view);
    let above = u64::from(picture.at.1) - 1;
    (row + u64::from(picture.part[1]) - above, row)
}

/// The cursor on the fourth row of the picture of `TEX`.
fn on_the_fourth_row(view: &mut EventLoop, on: bool) -> (u64, u64) {
    cursor_mode(view, on);
    ok(view, "view.goto", json!({"target": "line", "value": 25}));
    // From the top of the screen a step may be more than a row.
    while row_in_picture(view).0 < 3 {
        key(view, "j");
    }
    let at = row_in_picture(view);
    assert_eq!(at.0, 3, "the premise");
    at
}

#[test]
fn the_cursor_keeps_its_row_of_the_picture_when_the_text_above_grows() {
    for on in [false, true] {
        let formula = format!("$${TEX}$$");
        let mut v = shown(&text(&formula), &Pictures::of([(TEX, (12, 6))]));
        let at = on_the_fourth_row(&mut v.view, on);
        reload(&mut v, &format!("new\n\n{}", text(&formula)));
        settle(&mut v.view);
        assert_eq!(row_in_picture(&mut v.view), at, "the cursor mode {on}");
    }
}

/// The formula is its source until its new picture is there.
#[test]
fn the_cursor_keeps_its_row_over_a_picture_that_comes_after_the_reload() {
    let pictures = Pictures::of([(TEX, (12, 6))]);
    let mut v = shown(&text(&format!("$${TEX}$$")), &pictures);
    let at = on_the_fourth_row(&mut v.view, false);
    reload(&mut v, &text(&format!("$${NEW}$$")));
    settle(&mut v.view);
    assert_eq!(pictures_on(&mut v.view), [], "the premise");
    pictures.put(NEW, (12, 5));
    pictures.size(v.view.session_mut());
    settle(&mut v.view);
    assert_eq!(row_in_picture(&mut v.view), at);
}

#[test]
fn a_formula_a_search_has_opened_stays_open_when_it_is_edited() {
    let pictures = Pictures::of([(TEX, (12, 6)), (NEW, (12, 5))]);
    let mut v = shown(&text(&format!("$$\n{TEX}\n$$")), &pictures);
    found(&mut v.view, "Beta");
    assert_eq!(pictures_on(&mut v.view), [], "opened");
    reload(
        &mut v,
        &format!("new\n\n{}", text(&format!("$$\n{NEW}\n$$"))),
    );
    settle(&mut v.view);
    assert_eq!(pictures_on(&mut v.view), [], "it is still the one open");
    row_with(&mut v.view, NEW);
    run(&mut v.view, "search.clear");
    settle(&mut v.view);
    assert_eq!(nth_picture(&mut v.view, 0).tex, NEW);
}

/// A picture has no frame, so its first row is where that of the source was,
/// whichever row of that the cursor is on.
#[test]
fn a_clear_puts_the_picture_where_the_source_began() {
    let formula = "```math\nAlpha\n+ Beta\n- Gamma\n```";
    let pictures = Pictures::of([("Alpha + Beta - Gamma", (12, 7))]);
    for on in [false, true] {
        for (n, word) in ["Alpha", "Beta", "Gamma"].into_iter().enumerate() {
            let mut v = shown(&text(formula), &pictures);
            let view = &mut v.view;
            // All of the document is on the screen.
            resize(view, 60, 120);
            cursor_mode(view, on);
            found(view, word);
            let source = row_with(view, "\u{250c} math ") as u64;
            let row = screen_row(view);
            assert_eq!(row, source + 1 + n as u64, "the premise");
            run(view, "search.clear");
            settle(view);
            let (within, now) = row_in_picture(view);
            assert_eq!((within, now), (1 + n as u64, row), "{word}, {on}");
        }
    }
}

/// What was open is gone.
#[test]
fn a_formula_in_the_place_of_a_diagram_that_was_open_is_not_open() {
    let diagram = "```mermaid\nflowchart TD\n    a[Beta]\n```";
    let formula = "```math\nflowchart TD\n    a[Gamma]\n```";
    let pictures = Pictures::of([("flowchart TD a[Gamma]", (12, 3))]);
    let mut v = shown(&text(diagram), &pictures);
    found(&mut v.view, "Beta");
    assert_eq!(node(&mut v.view, "Beta"), As::Source, "opened");
    reload(&mut v, &text(formula));
    settle(&mut v.view);
    nth_picture(&mut v.view, 0);
}

/// Every cell of a room without its picture shows what the edges of one with
/// it do.
#[test]
fn a_room_whose_picture_is_not_there_is_marked_whole() {
    let pictures = Pictures::default();
    pictures.put_size(TEX, (12, 2));
    let mut v = shown(&format!("$${TEX}$$\n"), &pictures);
    cursor_mode(&mut v.view, true);
    let reversed = |view: &mut EventLoop| -> Vec<u16> {
        let style = |x| view.front_end().style_at(x, 1).unwrap();
        (0..60).filter(|x| style(*x).reverse).collect()
    };
    assert_eq!(reversed(&mut v.view), (0..14).collect::<Vec<_>>());
    pictures.put(TEX, (12, 2));
    pictures.size(v.view.session_mut());
    settle(&mut v.view);
    assert_eq!(reversed(&mut v.view), [0, 13]);
}

/// Checks that a clear moves nothing after a search for `Beta` in `block`,
/// with `prefix` before its lines, as the second block of a container that
/// begins with `above`.
#[track_caller]
fn assert_a_clear_moves_nothing(block: &str, above: &str, prefix: &str) {
    let block: String = block.lines().map(|l| format!("{prefix}{l}\n")).collect();
    let text = format!("top\n\n{above}{block}\n{}", paragraphs(0..40));
    let pictures = Pictures::of([("Alpha Beta", (12, 7))]);
    for on in [false, true] {
        let what = format!("the cursor mode {on}: {above}{block}");
        let mut v = shown(&text, &pictures);
        let view = &mut v.view;
        resize(view, 60, 40);
        settle(view);
        cursor_mode(view, on);
        let seen =
            |view: &mut EventLoop| (info(view)["top"].clone(), pictures_on(view), body(view));
        let before = seen(view);
        found(view, "Beta");
        let row = screen_row(view);
        run(view, "search.clear");
        settle(view);
        assert_eq!(seen(view), before, "{what}");
        assert_eq!(screen_row(view), row, "{what}");
    }
}

const DIAGRAM: &str = "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```";
const FORMULAS: [&str; 2] = ["$$Alpha Beta$$", "```math\nAlpha\nBeta\n```"];

/// The blank row above a block in a quote has the quote's bar.
#[test]
fn a_clear_leaves_a_diagram_further_down_in_a_quote_where_it_is() {
    assert_a_clear_moves_nothing(DIAGRAM, "> said\n>\n", "> ");
}

#[test]
fn a_clear_leaves_a_picture_further_down_in_a_quote_where_it_is() {
    for formula in FORMULAS {
        assert_a_clear_moves_nothing(formula, "> said\n>\n", "> ");
    }
}

#[test]
fn a_clear_leaves_a_diagram_in_a_quote_in_a_list_where_it_is() {
    assert_a_clear_moves_nothing(DIAGRAM, "- said\n\n  > said\n  >\n", "  > ");
}

#[test]
fn a_clear_leaves_a_picture_in_a_quote_in_a_list_where_it_is() {
    for formula in FORMULAS {
        assert_a_clear_moves_nothing(formula, "- said\n\n  > said\n  >\n", "  > ");
    }
}

/// The blank row there has nothing on it.
#[test]
fn a_clear_leaves_a_drawing_further_down_in_a_list_where_it_is() {
    for block in [DIAGRAM].iter().chain(&FORMULAS) {
        assert_a_clear_moves_nothing(block, "- said\n\n", "  ");
    }
}

/// The layout has no room for the rest of it.
#[test]
fn a_picture_larger_than_a_room_may_be_does_not_cover_the_text_under_it() {
    let pictures = Pictures::of([(TEX, (12, 1100))]);
    let mut v = shown(&format!("$${TEX}$$\n\nbelow\n"), &pictures);
    let view = &mut v.view;
    ok(view, "view.goto", json!({"target": "bottom"}));
    assert_eq!(row_with(view, "below"), 17);
    let picture = nth_picture(view, 0);
    assert_eq!((picture.at, picture.part), ((1, 1), [0, 984, 12, 16]));
}

/// The record stands where the document does, and has rows of its own.
#[test]
fn the_record_view_shows_no_picture_of_the_formula_beside_the_table() {
    let pictures = Pictures::of([(TEX, (12, 4))]);
    let text = format!("| a | b |\n|---|---|\n| one | two |\n\n$${TEX}$$\n");
    let mut v = shown(&text, &pictures);
    let view = &mut v.view;
    let picture = pictures_on(view);
    assert_eq!(picture.len(), 1, "the premise");
    ok(view, "view.cursor", json!({"line": 3}));
    ok(view, "view.record", json!({"enabled": true}));
    settle(view);
    row_with(view, "two");
    assert_eq!(pictures_on(view), []);
    ok(view, "view.record", json!({"enabled": false}));
    assert_eq!(pictures_on(view), picture);
}

/// The row of a drawing the cursor is on says nothing of a drawing of another
/// kind in its place, which comes later: the cursor is on its first row.
#[test]
fn a_row_of_a_diagram_is_not_kept_for_a_formula_in_its_place() {
    let pictures = Pictures::default();
    let mut v = shown(&text(DIAGRAM), &pictures);
    let in_diagram = |view: &mut EventLoop| screen_row(view) as i64 - tops(view)[0] as i64 - 1;
    put(&mut v, 25, 6);
    let view = &mut v.view;
    while in_diagram(view) < 4 {
        key(view, "j");
    }
    reload(
        &mut v,
        &text("```math\nflowchart TD\n    a[Alpha] --> b[Beta]\n```"),
    );
    settle(&mut v.view);
    assert_eq!(pictures_on(&mut v.view), [], "the premise");
    pictures.put("flowchart TD a[Alpha] --> b[Beta]", (12, 9));
    pictures.size(v.view.session_mut());
    settle(&mut v.view);
    assert_eq!(row_in_picture(&mut v.view).0, 0);
}

#[test]
fn a_row_of_a_picture_is_not_kept_for_a_diagram_in_its_place() {
    let mut v = shown(
        &text(&format!("$${TEX}$$")),
        &Pictures::of([(TEX, (12, 9))]),
    );
    put(&mut v, 25, 6);
    let view = &mut v.view;
    while row_in_picture(view).0 < 4 {
        key(view, "j");
    }
    // Line 25 is now the first of the code: the fence is where the blank
    // line was.
    let text = text(DIAGRAM).replace("\n\n```mermaid", "\n```mermaid");
    reload(&mut v, &text);
    settle(&mut v.view);
    let view = &mut v.view;
    assert_eq!(node(view, "Beta"), As::Drawing, "the premise");
    assert_eq!(cursor(view), 25, "the premise");
    assert_eq!(screen_row(view), tops(view)[0] as u64 + 1);
}
