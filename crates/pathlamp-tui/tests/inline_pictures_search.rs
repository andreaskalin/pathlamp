//! A search that leads into a formula with a picture within a line of text
//! shows the source of that formula and of no other (markdown 6,
//! room-in-a-line), until `search.clear`; one that leads to the text beside it
//! shows none. The line is then laid out as if the formula had no picture.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_theme::Underline;
use pathlamp_tui::{EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SUM: &str = "Alpha + Beta";
const PAIR: &str = "Gamma = Delta";

/// Two formulas in one line, each of whose words is nowhere else.
const LINE: &str = "Red words $Alpha + Beta$ Green ($Gamma = Delta$), Blue\n";

/// The line 25, with others over and under it.
fn text() -> String {
    around(LINE)
}

fn around(paragraph: &str) -> String {
    format!("{}{paragraph}\n{}", paragraphs(0..12), paragraphs(12..40))
}

fn pictures() -> Pictures {
    of_lines(&[(SUM, 6), (PAIR, 3)])
}

fn of_lines(given: &[(&str, u16)]) -> Pictures {
    let pictures = Pictures::default();
    for (tex, cols) in given {
        pictures.put(&in_line(tex), (*cols, 1));
    }
    pictures
}

fn shown_with(text: &str, height: u16, pictures: &Pictures) -> Viewer {
    let setup = Setup {
        size: Size { width: 76, height },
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
const WHOLE: u16 = 120;

/// How the formula `tex` is on the screen.
#[track_caller]
fn formula(view: &mut EventLoop, tex: &str) -> As {
    settle(view);
    let name = in_line(tex);
    let drawn = pictures_on(view).iter().any(|p| p.tex == name);
    let source = body(view).iter().any(|row| row.contains(&name));
    match (source, drawn) {
        (true, false) => As::Source,
        (false, true) => As::Drawing,
        (false, false) => As::Nowhere,
        (true, true) => panic!("{tex} is shown twice"),
    }
}

/// Which of the two formulas are their source, both being on the screen.
#[track_caller]
fn opened(view: &mut EventLoop) -> [bool; 2] {
    [SUM, PAIR].map(|tex| match formula(view, tex) {
        As::Source => true,
        As::Drawing => false,
        As::Nowhere => panic!("{tex} is not on the screen: {:#?}", body(view)),
    })
}

/// The row with the line, without the blanks at its end.
fn line(view: &mut EventLoop) -> String {
    let row = row_with(view, "Red words");
    body(view)[row].trim_end().to_owned()
}

fn mark(row: usize, text: &str) -> (usize, String) {
    (row, text.to_owned())
}

/// Each command that moves to a match, by a script: into the first of the two
/// and into the second.
#[test]
fn every_search_command_shows_the_source_of_the_formula_its_match_is_in_alone() {
    for (pattern, open, shown_there) in [
        (
            "Beta",
            [true, false],
            "Red words $Alpha + Beta$ Green (   ), Blue",
        ),
        (
            "Delta",
            [false, true],
            "Red words        Green ($Gamma = Delta$), Blue",
        ),
    ] {
        let run_all = |commands: &[(&str, Value)]| {
            let mut v = shown(WHOLE);
            let view = &mut v.view;
            assert_eq!(opened(view), [false, false], "the premise");
            for (method, params) in commands {
                ok(view, method, params.clone());
            }
            let what = format!("{commands:?}");
            assert_eq!(opened(view), open, "{what}");
            assert_eq!(line(view), shown_there, "{what}");
            let row = row_with(view, pattern);
            assert_eq!(marks(view), [mark(row, pattern)], "{what}");
            assert_eq!(screen_row(view), row as u64, "{what}");
            assert_eq!(location(view).0, 25, "{what}");
        };
        let start = |pattern: &str| ("search.start", json!({"pattern": pattern}));
        let none = |method: &'static str| (method, json!({}));
        run_all(&[start(pattern)]);
        let update = json!({"pattern": pattern});
        run_all(&[start(&pattern[..3]), ("search.update", update)]);
        run_all(&[start(pattern), none("search.accept")]);
        for step in ["search.next", "search.prev"] {
            for line in [3, 35] {
                run_all(&[
                    start(pattern),
                    none("search.accept"),
                    none("search.clear"),
                    ("view.cursor", json!({"line": line})),
                    none(step),
                ]);
            }
        }
    }
}

/// It is marked there, before the first, between the two and after them.
#[test]
fn a_match_in_the_text_beside_it_opens_none() {
    for on in [false, true] {
        let mut v = shown(WHOLE);
        let view = &mut v.view;
        cursor_mode(view, on);
        let before = pictures_on(view);
        assert_eq!(before.len(), 2, "the premise");
        for word in ["Red", "Green", "Blue"] {
            key(view, "/");
            typed(view, word);
            assert_eq!(opened(view), [false, false], "{word}, {on}: typed");
            key(view, "enter");
            settle(view);
            let row = row_with(view, "Red words");
            assert_eq!(pictures_on(view), before, "{word}, {on}");
            assert_eq!(marks(view), [mark(row, word)], "{word}, {on}");
            run(view, "search.clear");
            settle(view);
            assert_eq!(pictures_on(view), before, "{word}, {on}: cleared");
        }
        ok(view, "view.cursor", json!({"line": 21}));
        // No cell of a picture is marked for what is in the source of it.
        found(view, "Red|Alpha|Gamma|\\$");
        assert_eq!(opened(view), [false, false], "{on}");
        let red = row_with(view, "Red words");
        assert_eq!(marks(view), [mark(red, "Red")], "{on}");
    }
}

#[test]
fn n_goes_from_the_text_into_one_and_on_into_the_other() {
    let mut v = shown(WHOLE);
    let view = &mut v.view;
    found(view, "Red|Beta|Green|Delta|Blue");
    let at = |word: &str| text().find(word).unwrap() as u64;
    let steps = [
        ("Red", [false, false]),
        ("Beta", [true, false]),
        ("Green", [true, false]),
        ("Delta", [true, true]),
        ("Blue", [true, true]),
    ];
    for (n, (word, open)) in steps.into_iter().enumerate() {
        if n > 0 {
            key(view, "n");
        }
        assert_eq!(opened(view), open, "forward to {word}");
        assert_eq!(location(view).1, at(word), "forward to {word}");
    }
    assert_eq!(line(view), LINE.trim_end(), "both are source");
    for (word, _) in steps.into_iter().rev().skip(1) {
        key(view, "N");
        assert_eq!(opened(view), [true, true], "back to {word}");
        assert_eq!(location(view).1, at(word), "back to {word}");
    }
    key(view, "esc");
    assert_eq!(opened(view), [false, false], "cleared");
    found(view, "Delta");
    assert_eq!(opened(view), [false, true], "the second alone");
}

/// Typed, taken back and typed again: what another pattern led into is drawn
/// again, and giving up gives the screen back.
#[test]
fn the_prompt_opens_the_one_it_is_in_and_gives_the_screen_back() {
    for on in [false, true] {
        for (prompt, from) in [("/", 21), ("?", 33)] {
            let what = format!("{prompt}, the cursor mode {on}");
            let mut v = shown(WHOLE);
            let view = &mut v.view;
            ok(view, "view.cursor", json!({"line": from}));
            cursor_mode(view, on);
            let before = (all(view), pictures_on(view));
            key(view, prompt);
            typed(view, "Beta");
            assert_eq!(opened(view), [true, false], "{what}: typed");
            for _ in 0..4 {
                key(view, "backspace");
            }
            typed(view, "Delta");
            assert_eq!(opened(view), [false, true], "{what}: another");
            key(view, "esc");
            settle(view);
            assert_eq!((all(view), pictures_on(view)), before, "{what}: given up");
        }
    }
}

/// `search.abort` leaves open what was so before, in the same line too.
#[test]
fn an_abort_closes_what_the_search_opened_and_no_more() {
    let mut v = shown(WHOLE);
    let view = &mut v.view;
    found(view, "Beta");
    find(view, "Delta");
    assert_eq!(opened(view), [true, true]);
    run(view, "search.abort");
    assert_eq!(opened(view), [true, false]);
    run(view, "search.clear");
    assert_eq!(opened(view), [false, false]);
    find(view, "Delta");
    assert_eq!(opened(view), [false, true]);
    run(view, "search.abort");
    assert_eq!(opened(view), [false, false]);
}

/// On a screen that has all of the document and on one that has a part; the
/// cursor stays on its row, and in the cursor mode on the picture.
#[test]
fn a_clear_draws_it_again_and_leaves_the_cursor_on_it() {
    for height in [WHOLE, 16] {
        for on in [false, true] {
            for (pattern, tex) in [("Beta", SUM), ("Delta", PAIR)] {
                let what = format!("{pattern} in {height} rows, the cursor mode {on}");
                let mut v = shown(height);
                let view = &mut v.view;
                let before = pictures_on(view);
                found(view, pattern);
                assert_eq!(formula(view, tex), As::Source, "{what}");
                // An accepted search ends the cursor mode.
                cursor_mode(view, on);
                if on {
                    let col = LINE.find(pattern).unwrap() + 1;
                    ok(view, "view.cursor", json!({"line": 25, "col": col}));
                }
                run(view, "search.clear");
                settle(view);
                let shown = pictures_on(view);
                if height == WHOLE {
                    assert_eq!(shown, before, "{what}");
                }
                let picture = shown.into_iter().find(|p| p.tex == in_line(tex));
                let picture = picture.unwrap_or_else(|| panic!("{what}: not there"));
                assert_eq!(screen_row(view), u64::from(picture.at.1) - 1, "{what}");
                if on {
                    let at = ok(view, "view.cursor", json!({}));
                    let col = LINE.find(&in_line(tex)).unwrap() + 1;
                    let got = (at["line"].clone(), at["col"].clone());
                    assert_eq!(got, (json!(25), json!(col)), "{what}");
                }
            }
        }
    }
}

#[test]
fn what_is_open_stays_so_over_a_jump_another_width_and_the_text_as_written() {
    let mut v = shown(WHOLE);
    let path = v.path.to_str().unwrap().to_owned();
    let view = &mut v.view;
    found(view, "Delta");
    ok(view, "nav.goto", json!({"path": path, "line": 1}));
    assert_eq!(opened(view), [false, true], "a jump");
    resize(view, 70, WHOLE);
    assert_eq!(opened(view), [false, true], "another width");
    key(view, "=");
    assert_eq!(opened(view), [true, true], "as written");
    key(view, "=");
    assert_eq!(opened(view), [false, true], "rendered");
    set_draw(view, false);
    assert_eq!(opened(view), [true, true], "nothing drawn");
    set_draw(view, true);
    assert_eq!(opened(view), [false, true], "drawn");
    ok(view, "nav.goto", json!({"path": path, "line": 25}));
    assert_eq!(opened(view), [false, true], "a jump opens none");
}

/// The document is another: text over the line, in it, and formulas before the
/// one that is open, in the same line too.
#[test]
fn a_reload_leaves_the_one_that_is_open_open_and_opens_no_other() {
    for (pattern, open) in [("Beta", [true, false]), ("Delta", [false, true])] {
        for (what, paragraph) in [
            ("text over it", format!("new\n\n{LINE}")),
            ("a line over it", format!("new line\n{LINE}")),
            ("text before it", format!("new {LINE}")),
            ("a formula before it", format!("so $other$ {LINE}")),
            (
                "a formula between them",
                LINE.replace("Green", "$other$ Green"),
            ),
            ("a formula over it", format!("so $other$\n\n{LINE}")),
            ("in a quote", format!("> {LINE}")),
        ] {
            let given = pictures();
            given.put(&in_line("other"), (7, 1));
            let mut v = shown_with(&text(), WHOLE, &given);
            found(&mut v.view, pattern);
            assert_eq!(opened(&mut v.view), open, "the premise");
            reload(&mut v, &around(&paragraph));
            let what = format!("{pattern}, {what}");
            let view = &mut v.view;
            assert_eq!(opened(view), open, "{what}");
            if paragraph.contains("other") {
                assert_eq!(formula(view, "other"), As::Drawing, "{what}");
            }
            run(view, "search.clear");
            assert_eq!(opened(view), [false, false], "{what}: cleared");
        }
    }
}

/// Edited it is the same one; gone, no other is open in its place.
#[test]
fn a_reload_that_edits_it_keeps_it_open_and_one_without_it_opens_none() {
    let given = pictures();
    given.put(&in_line("Alpha - Beta"), (12, 1));
    let mut v = shown_with(&text(), WHOLE, &given);
    found(&mut v.view, "Beta");
    reload(&mut v, &text().replace("+ Beta", "- Beta"));
    let view = &mut v.view;
    assert_eq!(formula(view, "Alpha - Beta"), As::Source, "edited");
    assert_eq!(formula(view, PAIR), As::Drawing, "edited");
    for without in ["$Alpha + Beta$ ", "Red words $Alpha + Beta$ Green "] {
        let mut v = shown_with(&text(), WHOLE, &pictures());
        found(&mut v.view, "Beta");
        reload(&mut v, &text().replace(without, ""));
        let view = &mut v.view;
        assert_eq!(formula(view, SUM), As::Nowhere, "gone");
        assert_eq!(formula(view, PAIR), As::Drawing, "gone: {without:?}");
    }
}

/// Of the same formula twice in a line, the one the search has led into.
#[test]
fn of_two_that_are_the_same_the_one_with_the_match_is_open() {
    let twins = LINE.replace(PAIR, SUM);
    let open_first = "Red words $Alpha + Beta$ Green (      ), Blue";
    let open_second = "Red words        Green ($Alpha + Beta$), Blue";
    for (steps, expected) in [(0, open_first), (1, open_second)] {
        let mut v = shown_with(&around(&twins), WHOLE, &pictures());
        let view = &mut v.view;
        found(view, "Beta");
        if steps == 1 {
            run(view, "search.clear");
            key(view, "n");
        }
        settle(view);
        assert_eq!(line(view), expected);
        assert_eq!(pictures_on(view).len(), 1, "one is open");
        reload(&mut v, &format!("new\n\n{}", around(&twins)));
        settle(&mut v.view);
        assert_eq!(line(&mut v.view), expected, "a reload");
    }
}

/// In a heading, other markup, a list, a quote and a table: with the rows of a
/// viewer that has no picture of the one that is open.
#[test]
fn everywhere_the_open_one_is_as_without_its_picture() {
    let line = LINE.trim_end();
    for written in [
        format!("## {line}\n"),
        format!("*{line}*\n"),
        "Red words [$Alpha + Beta$ Green](other.md) **($Gamma = Delta$), Blue**\n".to_owned(),
        format!("- {line}\n"),
        format!("> - {line}\n"),
        format!(
            "| a | $Gamma = Delta$ |\n|---|---|\n| b | {} |\n",
            &line[..30]
        ),
        "| $Alpha + Beta$ |\n|---|\n| $Gamma = Delta$ |\n".to_owned(),
    ] {
        let text = format!("start\n\n{written}\nend\n");
        for (pattern, other) in [("Beta", (PAIR, 3)), ("Delta", (SUM, 6))] {
            let mut v = shown_with(&text, 40, &pictures());
            let mut without = shown_with(&text, 40, &of_lines(&[other]));
            let before = pictures_on(&mut v.view);
            assert_eq!(before.len(), 2, "{text}");
            for view in [&mut v.view, &mut without.view] {
                found(view, pattern);
                settle(view);
            }
            let (view, without) = (&mut v.view, &mut without.view);
            assert_eq!(body(view), body(without), "{pattern}: {text}");
            assert_eq!(marks(view), marks(without), "{pattern}: {text}");
            assert_eq!(pictures_on(view), pictures_on(without), "{pattern}: {text}");
            run(view, "search.clear");
            settle(view);
            assert_eq!(pictures_on(view), before, "{pattern}: {text}");
        }
    }
}

/// What a search has led into stays its source until the clear, also a formula
/// that had no place for its picture then: wherever it gets one, the match
/// would be under it.
#[test]
fn one_without_a_place_stays_open_when_it_gets_one() {
    type Act = fn(&mut Viewer, &Pictures);
    let acts: [(&str, Act); 4] = [
        ("a wider window", |_, _| ()),
        ("lines joined, and wider", |v, _| {
            for (name, value) in [("view.join_lines", false), ("view.join_lines", true)] {
                let set = json!({"name": name, "value": value});
                ok(&mut v.view, "config.set", set);
                resize(&mut v.view, 76, WHOLE);
            }
        }),
        ("another size of the font", |v, given| {
            given.put(&in_line(SUM), (6, 1));
            given.size(v.view.session_mut());
            ok(&mut v.view, "view.redraw", json!({}));
        }),
        ("a reload", |v, given| {
            given.put(&in_line(SUM), (6, 1));
            given.size(v.view.session_mut());
            reload(v, &around(&format!("More {LINE}")));
        }),
    ];
    for (what, act) in acts {
        for size in [(40, 1), (6, 2)] {
            let given = Pictures::default();
            given.put(&in_line(SUM), size);
            let mut v = shown_with(&text(), WHOLE, &given);
            resize(&mut v.view, 30, WHOLE);
            assert!(formula(&mut v.view, SUM) == As::Source, "the premise");
            ok(&mut v.view, "search.start", json!({"pattern": "Beta"}));
            ok(&mut v.view, "search.accept", json!({}));
            act(&mut v, &given);
            given.put(&in_line(SUM), (6, 1));
            given.size(v.view.session_mut());
            resize(&mut v.view, 76, WHOLE);
            let what = format!("{what}, from {size:?}");
            assert!(formula(&mut v.view, SUM) == As::Source, "{what}");
            let row = row_with(&mut v.view, "Beta");
            // A reload takes the marks away in any text.
            let marked = marks(&mut v.view);
            let is_reloaded = what.starts_with("a reload");
            assert!(is_reloaded || marked == [mark(row, "Beta")], "{what}");
            ok(&mut v.view, "search.clear", json!({}));
            assert!(formula(&mut v.view, SUM) == As::Drawing, "{what}: cleared");
        }
    }
}

/// Of two that match, the one the search has not led into has a picture still.
/// The match begins in the text before it and is marked there alone, whether
/// the bitmap is there or not.
#[test]
fn a_match_under_a_picture_is_not_marked() {
    for has_bitmap in [true, false] {
        let given = pictures();
        if !has_bitmap {
            given.put_size(&in_line(PAIR), (3, 1));
        }
        let mut v = shown_with(&text(), WHOLE, &given);
        let view = &mut v.view;
        ok(
            view,
            "search.start",
            json!({"pattern": r"Beta|\(.Gamma", "mode": "regex"}),
        );
        assert_eq!(line(view), "Red words $Alpha + Beta$ Green (   ), Blue");
        let y = u16::try_from(row_with(view, "Red words")).unwrap() + 1;
        let first = "Red words $Alpha + Beta$ Green (".len();
        let is_marked = |x: usize| {
            let look = view.front_end().style_at(u16::try_from(x).unwrap(), y);
            let look = look.unwrap();
            look.reverse || look.underline != Underline::None
        };
        let marked: Vec<bool> = (first - 1..first + 4).map(is_marked).collect();
        let text_alone = [true, false, false, false, false];
        assert_eq!(marked, text_alone, "the bitmap there: {has_bitmap}");
    }
}

/// The formula has no rows of its own to count from: the cursor is on the row
/// with it, in a paragraph of several lines and of one that is wrapped.
#[test]
fn a_clear_leaves_the_cursor_on_the_row_of_a_long_paragraph() {
    let short = "Few words on it.\n".repeat(17);
    let long = "Many words are before it. ".repeat(12);
    for before in [
        &short,
        &long,
        &format!("- {long}"),
        &format!("{long}\n{short}"),
    ] {
        for width in [40, 76] {
            for (pattern, tex) in [("Beta", SUM), ("Delta", PAIR)] {
                let given = pictures();
                let mut v = shown_with(&around(&format!("{before}{LINE}")), WHOLE, &given);
                let view = &mut v.view;
                resize(view, width, WHOLE);
                found(view, pattern);
                assert_ne!(formula(view, tex), As::Drawing, "the premise");
                run(view, "search.clear");
                // The text is laid out again when another picture comes.
                for cols in [3, 5, 4] {
                    given.put(&in_line(PAIR), (cols, 1));
                    given.size(view.session_mut());
                    ok(view, "view.redraw", json!({}));
                    settle(view);
                    let shown = pictures_on(view);
                    let picture = shown.into_iter().find(|p| p.tex == in_line(tex)).unwrap();
                    let row = u64::from(picture.at.1) - 1;
                    let what = format!("{pattern}, {width}, {cols}: {before:?}");
                    assert_eq!(screen_row(view), row, "{what}");
                }
            }
        }
    }
}
