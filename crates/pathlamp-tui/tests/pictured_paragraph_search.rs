//! A search that leads into a formula shown as its picture in a paragraph shows
//! the source of that formula and of no other (markdown 6,
//! formula-in-a-paragraph), until `search.clear`; one that leads to the text
//! beside it shows none. The paragraph is then laid out as if the formula had
//! no picture.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};

const SUM: &str = "Alpha + Beta";
const PAIR: &str = "Gamma = Delta";

/// Two formulas in one paragraph, each of whose words is nowhere else.
const PARAGRAPH: &str = "\
Red words
$$Alpha + Beta$$
Green words
$$Gamma = Delta$$
Blue words
";

/// The paragraph on the lines 25 to 29, with others over and under it.
fn text() -> String {
    around(PARAGRAPH)
}

fn around(paragraph: &str) -> String {
    format!("{}{paragraph}\n{}", paragraphs(0..12), paragraphs(12..40))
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

/// Which of the two formulas are their source, both being on the screen.
#[track_caller]
fn opened(view: &mut EventLoop) -> [bool; 2] {
    [SUM, PAIR].map(|tex| match formula(view, tex) {
        As::Source => true,
        As::Drawing => false,
        As::Nowhere => panic!("{tex} is not on the screen: {:#?}", body(view)),
    })
}

/// The rows of the paragraph, without the blanks at their ends.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let first = row_with(view, "Red words");
    let last = row_with(view, "Blue words");
    let rows = body(view)[first..=last].to_vec();
    rows.iter().map(|row| row.trim_end().to_owned()).collect()
}

fn mark(row: usize, text: &str) -> (usize, String) {
    (row, text.to_owned())
}

/// Each command that moves to a match, by a script: into the first of the two
/// and into the second.
#[test]
fn every_search_command_shows_the_source_of_the_formula_its_match_is_in_alone() {
    for (pattern, line, open, shown_there) in [
        (
            "Beta",
            26,
            [true, false],
            vec![
                "Red words $$Alpha + Beta$$ Green words",
                "",
                "",
                "",
                "Blue words",
            ],
        ),
        (
            "Delta",
            28,
            [false, true],
            vec![
                "Red words",
                "",
                "",
                "",
                "",
                "",
                "Green words $$Gamma = Delta$$ Blue words",
            ],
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
            assert_eq!(rows(view), shown_there, "{what}");
            let row = row_with(view, pattern);
            assert_eq!(marks(view), [mark(row, pattern)], "{what}");
            assert_eq!(screen_row(view), row as u64, "{what}");
            assert_eq!(location(view).0, line, "{what}");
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

/// It is marked there, over the first, between the two and under them.
#[test]
fn a_match_in_the_text_beside_it_opens_none() {
    for on in [false, true] {
        let mut v = shown(WHOLE);
        let view = &mut v.view;
        cursor_mode(view, on);
        let before = pictures_on(view);
        for word in ["Red", "Green", "Blue"] {
            key(view, "/");
            typed(view, word);
            assert_eq!(opened(view), [false, false], "{word}, {on}: typed");
            key(view, "enter");
            let row = row_with(view, &format!("{word} words"));
            assert_eq!(pictures_on(view), before, "{word}, {on}");
            assert_eq!(screen_row(view), row as u64, "{word}, {on}");
            assert_eq!(marks(view), [mark(row, word)], "{word}, {on}");
            run(view, "search.clear");
            assert_eq!(pictures_on(view), before, "{word}, {on}: cleared");
            assert_eq!(screen_row(view), row as u64, "{word}, {on}: cleared");
        }
        found(view, "words");
        for _ in 0..4 {
            key(view, "n");
            assert_eq!(pictures_on(view), before, "from one to the next, {on}");
        }
        run(view, "search.clear");
        ok(view, "view.cursor", json!({"line": 21}));
        // No cell of a room is marked for what is in the source of it.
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
    let steps = [
        (25, [false, false]),
        (26, [true, false]),
        (27, [true, false]),
        (28, [true, true]),
        (29, [true, true]),
    ];
    for (n, (line, open)) in steps.into_iter().enumerate() {
        if n > 0 {
            key(view, "n");
        }
        assert_eq!((location(view).0, opened(view)), (line, open), "forward");
    }
    assert_eq!(rows(view).len(), 2, "one text again: {:#?}", rows(view));
    for (line, _) in steps.into_iter().rev().skip(1) {
        key(view, "N");
        let at = (location(view).0, opened(view));
        assert_eq!(at, (line, [true, true]), "back");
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

/// `search.abort` leaves open what was so before, in the same paragraph too.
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
    find(view, "Delta");
    run(view, "search.abort");
    assert_eq!(opened(view), [false, false]);
}

/// The room is where it was, on a screen that has all of the document and on
/// one that has a part, and the cursor is on it.
#[test]
fn a_clear_draws_it_again_and_puts_the_cursor_on_it() {
    for height in [WHOLE, 16] {
        for on in [false, true] {
            for (pattern, tex) in [("Beta", SUM), ("Delta", PAIR)] {
                let what = format!("{pattern} in {height} rows, the cursor mode {on}");
                let mut v = shown(height);
                let view = &mut v.view;
                let before = pictures_on(view);
                cursor_mode(view, on);
                found(view, pattern);
                assert_eq!(formula(view, tex), As::Source, "{what}");
                run(view, "search.clear");
                settle(view);
                let shown = pictures_on(view);
                if height == WHOLE {
                    assert_eq!(shown, before, "{what}");
                }
                let picture = shown.into_iter().find(|p| p.tex == tex);
                let picture = picture.unwrap_or_else(|| panic!("{what}: not there"));
                let first = u64::from(picture.at.1) - 1;
                let rows = first..first + u64::from(picture.part[3]);
                assert!(rows.contains(&screen_row(view)), "{what}");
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
    resize(view, 50, WHOLE);
    assert_eq!(opened(view), [false, true], "another width");
    key(view, "=");
    assert_eq!(opened(view), [true, true], "as written");
    key(view, "=");
    assert_eq!(opened(view), [false, true], "rendered");
    ok(view, "nav.goto", json!({"path": path, "line": 26}));
    assert_eq!(opened(view), [false, true], "a jump opens none");
    let value = json!({"name": "view.join_lines", "value": false});
    ok(view, "config.set", value);
    assert_eq!(opened(view), [false, true], "lines not joined");
    let expected = ["Green words", "$$Gamma = Delta$$", "Blue words"];
    let shown = rows(view);
    assert_eq!(shown[shown.len() - 3..], expected);
}

/// The document is another: text over the paragraph, in it, and formulas over
/// the one that is open, in the same paragraph too.
#[test]
fn a_reload_leaves_the_one_that_is_open_open_and_opens_no_other() {
    for (pattern, open) in [("Beta", [true, false]), ("Delta", [false, true])] {
        for (what, paragraph) in [
            ("text over it", format!("new\n\n{PARAGRAPH}")),
            ("a line over it", format!("new line\n{PARAGRAPH}")),
            ("a formula over it", format!("$$other$$\n{PARAGRAPH}")),
            (
                "a formula between them",
                PARAGRAPH.replace("Green", "$$other$$\nGreen"),
            ),
            ("a block over it", format!("$$other$$\n\n{PARAGRAPH}")),
            (
                "in a quote",
                format!("> {}\n", PARAGRAPH.replace('\n', "\n> ")),
            ),
        ] {
            let given = pictures();
            given.put("other", (7, 2));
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
    given.put("Alpha - Beta", (12, 4));
    let mut v = shown_with(&text(), WHOLE, &given);
    found(&mut v.view, "Beta");
    reload(&mut v, &text().replace("+ Beta", "- Beta"));
    let view = &mut v.view;
    assert_eq!(formula(view, "Alpha - Beta"), As::Source, "edited");
    assert_eq!(formula(view, PAIR), As::Drawing, "edited");
    for without in ["$$Alpha + Beta$$\n", "$$Alpha + Beta$$\nGreen words\n"] {
        let mut v = shown_with(&text(), WHOLE, &pictures());
        found(&mut v.view, "Beta");
        reload(&mut v, &text().replace(without, ""));
        let view = &mut v.view;
        assert_eq!(formula(view, SUM), As::Nowhere, "gone");
        assert_eq!(formula(view, PAIR), As::Drawing, "gone: {without:?}");
    }
}

/// Of the same formula twice in a paragraph, the one the search has led into.
#[test]
fn of_two_that_are_the_same_the_one_with_the_match_is_open() {
    let twins = PARAGRAPH.replace(PAIR, SUM);
    for steps in [0, 1] {
        let mut v = shown_with(&around(&twins), WHOLE, &pictures());
        let view = &mut v.view;
        ok(view, "search.start", json!({"pattern": "Beta"}));
        ok(view, "search.accept", json!({}));
        if steps == 1 {
            run(view, "search.clear");
            key(view, "n");
        }
        // Which of the two is over the green words, or has them beside it.
        let is_first = |view: &mut EventLoop| {
            settle(view);
            assert_eq!(pictures_on(view).len(), 1, "one is open");
            let row = row_with(view, "Green words");
            body(view)[row].contains("$$ Green")
        };
        assert_eq!(is_first(view), steps == 0, "{steps}");
        reload(&mut v, &format!("new\n\n{}", around(&twins)));
        assert_eq!(is_first(&mut v.view), steps == 0, "{steps}: a reload");
    }
}

/// In a list, a quote and a footnote, with the rows of a viewer that has no
/// picture of the one that is open.
#[test]
fn in_a_container_the_open_one_is_as_without_its_picture() {
    for (first, others) in [
        ("- ", "  "),
        ("> ", "> "),
        ("- > ", "  > "),
        ("[^1]: ", "    "),
    ] {
        let lines = PARAGRAPH.lines().enumerate();
        let written: String = lines
            .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
            .collect();
        let text = format!("start[^1]\n\n{written}\nend\n");
        for (pattern, other) in [("Beta", (PAIR, (9, 3))), ("Delta", (SUM, (14, 5)))] {
            let mut v = shown_with(&text, 40, &pictures());
            let mut without = shown_with(&text, 40, &Pictures::of([other]));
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
