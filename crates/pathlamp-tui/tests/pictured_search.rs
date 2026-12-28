//! A search that leads into a formula shown as its picture shows its source,
//! as it does in a drawn diagram (markdown 6, room-for-pictures), until
//! `search.clear`. The reference is a viewer that never draws, which is given
//! the same.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};

const SUM: &str = "Alpha + Beta";
const PAIR: &str = "Gamma = Delta";

/// Two formulas, one of either kind, whose words are nowhere else:
///
/// ```text
/// 1-23 paragraphs 0-11     25 SUM
/// 27-33 paragraphs 12-15   35-37 PAIR, itself on 36
/// 39-85 paragraphs 16-39
/// ```
fn text() -> String {
    format!(
        "{}$${SUM}$$\n\n{}```math\n{PAIR}\n```\n\n{}",
        paragraphs(0..12),
        paragraphs(12..16),
        paragraphs(16..40)
    )
}

fn pictures() -> Pictures {
    Pictures::of([(SUM, (14, 5)), (PAIR, (9, 3))])
}

fn shown_with(text: &str, height: u16, pictures: &Pictures) -> Viewer {
    let setup = Setup {
        size: Size { width: 60, height },
        pictures: Some(pictures.clone()),
        ..Setup::default()
    };
    let mut v = viewer(text, setup);
    settle(&mut v.view);
    v
}

fn shown(height: u16) -> Viewer {
    shown_with(&text(), height, &pictures())
}

/// More rows than the document has.
const WHOLE: u16 = 140;

/// How the formula `tex` is on the screen.
#[track_caller]
fn formula(view: &mut EventLoop, tex: &str) -> As {
    settle(view);
    let drawn = pictures_on(view).iter().any(|picture| picture.tex == tex);
    let source = body(view).iter().any(|row| row.contains(tex));
    match (source, drawn) {
        (true, false) => As::Source,
        (false, true) => As::Drawing,
        (false, false) => As::Nowhere,
        (true, true) => panic!("{tex} is shown twice"),
    }
}

/// Which of the formulas are their source, both being on the screen.
#[track_caller]
fn opened(view: &mut EventLoop) -> [bool; 2] {
    [SUM, PAIR].map(|tex| match formula(view, tex) {
        As::Source => true,
        As::Drawing => false,
        As::Nowhere => panic!("{tex} is not on the screen: {:#?}", body(view)),
    })
}

/// Checks that the search is at `Beta` in the first formula, which is its
/// source, that only this is marked, and that the other is its picture.
#[track_caller]
fn assert_led_to_beta(view: &mut EventLoop, what: &str) {
    assert_eq!(opened(view), [true, false], "{what}");
    let row = row_with(view, &format!("$${SUM}$$"));
    assert_eq!(marks(view), [(row, "Beta".to_owned())], "{what}");
    assert_eq!((cursor(view), screen_row(view)), (25, row as u64), "{what}");
    assert!(said(view).starts_with("25/"), "{what}");
}

/// Each command that moves to a match, by a script.
#[test]
fn every_search_command_shows_the_source_of_the_formula_its_match_is_in() {
    let run_all = |commands: &[(&str, Value)]| {
        let mut v = shown(WHOLE);
        assert_eq!(opened(&mut v.view), [false, false], "the premise");
        for (method, params) in commands {
            ok(&mut v.view, method, params.clone());
        }
        assert_led_to_beta(&mut v.view, &format!("{commands:?}"));
    };
    let start = |pattern: &str| ("search.start", json!({"pattern": pattern}));
    let none = |method: &'static str| (method, json!({}));
    run_all(&[start("Beta")]);
    run_all(&[start("Bet"), ("search.update", json!({"pattern": "Beta"}))]);
    run_all(&[start("Beta"), none("search.accept")]);
    for step in ["search.next", "search.prev"] {
        for line in [3, 31] {
            run_all(&[
                start("Beta"),
                none("search.accept"),
                none("search.clear"),
                ("view.cursor", json!({"line": line})),
                none(step),
            ]);
        }
    }
}

#[test]
fn the_search_prompt_shows_the_source_as_the_line_is_typed_and_accepted() {
    for on in [false, true] {
        for (prompt, from) in [("/", 21), ("?", 31)] {
            let what = format!("{prompt}, the cursor mode {on}");
            let mut v = shown(WHOLE);
            let view = &mut v.view;
            ok(view, "view.cursor", json!({"line": from}));
            cursor_mode(view, on);
            let before = (all(view), pictures_on(view));
            key(view, prompt);
            typed(view, "Beta");
            assert_eq!(opened(view), [true, false], "{what}: typed");
            key(view, "esc");
            settle(view);
            assert_eq!((all(view), pictures_on(view)), before, "{what}: given up");
            key(view, prompt);
            typed(view, "Beta");
            key(view, "enter");
            assert_led_to_beta(view, &format!("{what}: accepted"));
            run(view, "search.clear");
            assert_eq!(opened(view), [false, false], "{what}: cleared");
            assert_eq!(pictures_on(view), before.1, "{what}: cleared");
            key(view, if prompt == "/" { "n" } else { "N" });
            assert_led_to_beta(view, &format!("{what}: again"));
        }
    }
}

/// In a list and in a quote too, where the source has its prefixes.
#[test]
fn a_formula_in_a_container_is_opened_and_shown_again() {
    for (first, others) in [
        ("- ", "  "),
        ("> ", "> "),
        ("- > ", "  > "),
        ("[^1]: ", "    "),
    ] {
        for formula in [format!("$${SUM}$$\n"), format!("```math\n{SUM}\n```\n")] {
            let lines = formula.lines().enumerate();
            let written: String = lines
                .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
                .collect();
            let text = format!("above[^1]\n\n{written}\nbelow\n");
            let mut v = shown_with(&text, 30, &pictures());
            let mut never = plain(&text, 60, 30);
            let picture = pictures_on(&mut v.view);
            assert_eq!(picture.len(), 1, "{text}");
            for view in [&mut v.view, &mut never.view] {
                found(view, "Beta");
            }
            settle(&mut v.view);
            assert_eq!(body(&mut v.view), body(&mut never.view), "{text}");
            assert_eq!(marks(&mut v.view), marks(&mut never.view), "{text}");
            run(&mut v.view, "search.clear");
            settle(&mut v.view);
            assert_eq!(pictures_on(&mut v.view), picture, "{text}");
        }
    }
}

#[test]
fn a_formula_stays_open_while_the_search_goes_on_elsewhere() {
    let mut v = shown(WHOLE);
    let view = &mut v.view;
    found(view, "Beta|paragraph 13|Delta");
    assert_eq!(opened(view), [true, false]);
    key(view, "n");
    assert_eq!((cursor(view), opened(view)), (29, [true, false]));
    key(view, "n");
    assert_eq!((cursor(view), opened(view)), (36, [true, true]));
    key(view, "N");
    assert_eq!((cursor(view), opened(view)), (29, [true, true]));
    ok(view, "view.cursor", json!({"line": 60}));
    let path = v.path.to_str().unwrap().to_owned();
    ok(view, "nav.goto", json!({"path": path, "line": 1}));
    assert_eq!(opened(view), [true, true], "a jump");
    resize(view, 50, WHOLE);
    assert_eq!(opened(view), [true, true], "another width");
    find(view, "nowhere");
    assert_eq!(opened(view), [true, true], "without a match");
    key(view, "esc");
    assert_eq!(opened(view), [false, false], "cleared");
}

/// `=` shows the document as written, with what the search has found marked,
/// and leaves a formula that is open open.
#[test]
fn as_written_is_the_source_whatever_a_search_does() {
    let mut v = shown(WHOLE);
    let view = &mut v.view;
    found(view, "Beta");
    for _ in 0..2 {
        key(view, "=");
        assert_eq!(opened(view), [true, true], "as written");
        key(view, "=");
        assert_eq!(opened(view), [true, false], "rendered");
    }
    run(view, "search.clear");
    key(view, "=");
    found(view, "Delta");
    key(view, "=");
    assert_eq!(opened(view), [false, false], "opened by none");
}

/// Only what a search leads to is opened.
#[test]
fn neither_a_jump_nor_a_match_elsewhere_opens_a_formula() {
    let mut v = shown(WHOLE);
    let path = v.path.to_str().unwrap().to_owned();
    let view = &mut v.view;
    found(view, "paragraph 0|Alpha|Beta|Gamma|x|\\$");
    assert_eq!(opened(view), [false, false]);
    let marked = marks(view);
    assert_eq!(marked.len(), 1, "no cell of a room: {marked:?}");
    for line in [25, 36] {
        ok(view, "nav.goto", json!({"path": path, "line": line}));
        assert_eq!(opened(view), [false, false], "line {line}");
    }
}

/// While a search has it open a picture that comes, and one that changes, is
/// not shown; after the clear it is, in the size it has then.
#[test]
fn a_picture_that_comes_while_the_formula_is_open_waits_for_the_clear() {
    let given = pictures();
    let mut v = shown_with(&text(), WHOLE, &given);
    let view = &mut v.view;
    found(view, "Beta");
    given.put(SUM, (20, 2));
    given.size(view.session_mut());
    assert_led_to_beta(view, "another picture");
    run(view, "search.clear");
    settle(view);
    let parts: Vec<_> = pictures_on(view).into_iter().map(|p| p.part).collect();
    assert_eq!(parts, [[0, 0, 20, 2], [0, 0, 9, 3]]);
}

/// The picture of the formula that is open is above the place the search began
/// at, whose row is another when it is drawn with the new one: the search goes
/// back there as in a viewer that had that picture from the start.
#[test]
fn a_search_goes_back_to_its_start_under_an_open_formula_with_another_picture() {
    let begun = |on: bool, line: u64, before: u16, now: u16| {
        let given = Pictures::of([(SUM, (14, before)), (PAIR, (9, 3))]);
        let mut v = shown_with(&text(), 24, &given);
        cursor_mode(&mut v.view, on);
        put(&mut v, line, 8);
        find(&mut v.view, "Beta");
        assert_eq!(formula(&mut v.view, SUM), As::Source, "the premise");
        given.put(SUM, (14, now));
        given.size(v.view.session_mut());
        assert_eq!(formula(&mut v.view, SUM), As::Source, "the premise");
        v
    };
    // The names of the two files are in the bars.
    let seen = |view: &mut EventLoop| {
        let mut seen = all(view);
        seen["screen"] = json!(body(view));
        seen
    };
    for on in [false, true] {
        for line in [45, 61] {
            for (before, now) in [(5, 2), (2, 9)] {
                for pattern in ["nowhere", "paragraph 3", "Delta"] {
                    let what = format!("{pattern} from {line}, {before} to {now} rows, {on}");
                    let mut had = begun(on, line, now, now);
                    let mut v = begun(on, line, before, now);
                    for view in [&mut had.view, &mut v.view] {
                        ok(view, "search.update", json!({"pattern": pattern}));
                        settle(view);
                    }
                    assert_eq!(seen(&mut v.view), seen(&mut had.view), "{what}");
                    for view in [&mut had.view, &mut v.view] {
                        run(view, "search.abort");
                        settle(view);
                    }
                    assert_eq!(seen(&mut v.view), seen(&mut had.view), "{what}: given up");
                }
            }
        }
    }
}

/// The match is on the screen, and so is the room after the clear, on a
/// screen that shows a part of the document.
#[test]
fn on_a_small_screen_the_cursor_is_on_the_match_and_then_on_the_picture() {
    for on in [false, true] {
        for (pattern, tex, lines) in [("Beta", SUM, 25..=25), ("Delta", PAIR, 35..=37)] {
            let mut v = shown(14);
            let view = &mut v.view;
            cursor_mode(view, on);
            key(view, "/");
            typed(view, pattern);
            key(view, "enter");
            assert_eq!(formula(view, tex), As::Source, "{pattern}, {on}");
            let row = row_with(view, tex);
            assert_eq!(screen_row(view), row as u64, "{pattern}, {on}");
            run(view, "search.clear");
            settle(view);
            let picture = pictures_on(view).into_iter().find(|p| p.tex == tex);
            let picture = picture.unwrap_or_else(|| panic!("{pattern}, {on}"));
            let first = u64::from(picture.at.1) - 1;
            let rows = first..first + u64::from(picture.part[3]);
            assert!(rows.contains(&screen_row(view)), "{pattern}, {on}");
            assert!(lines.contains(&cursor(view)), "{pattern}, {on}");
        }
    }
}
