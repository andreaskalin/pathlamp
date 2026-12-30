//! A picture within a line of text is selected, copied, clicked and moved over
//! as one word, whole with its dollar signs or not at all, and its cells are
//! underlined where the selection or the cursor covers it (markdown 6,
//! room-in-a-line): it has no blank columns beside it, and its ink is not seen
//! on reversed cells.

mod draw_common;
mod drawn_copy_common;
mod inline_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::{pictured, put, whole_lines};
use inline_common::*;
use mouse_select_common::{copied, motion, release, sel_range};
use pathlamp_theme::Underline;
use pathlamp_tui::EventLoop;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::{Value, json};

const PICTURES: [(&str, u16); 4] = [("x", 4), ("y+1", 1), ("z", 7), ("u", 3)];

const TEXTS: [&str; 6] = [
    "Of $x$ and ($y+1$), it is $z$.\nSecond $u$ here\n",
    "$x$ $z$ two beside\n",
    "> so *it is $x$* in\n> a **$z$ quote**\n",
    "- one $u$\n- $y+1$\n",
    "## The $x$ of it\n\nand $z$ on\n",
    "| a | b $u$ |\n|---|---|\n| $x$ | so $z$ is |\n",
];

fn twins(text: &str) -> Twins {
    Twins::new(text, &PICTURES, (60, 16))
}

/// The cells of the document that are underlined, from 0.
fn underlined(view: &mut EventLoop) -> Vec<(u16, u16)> {
    underlined_in(view, (60, 16))
}

/// The same on a screen of `size`.
fn underlined_in(view: &mut EventLoop, size: (u16, u16)) -> Vec<(u16, u16)> {
    let cells = (1..size.1 - 1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
    let is_on = |(x, y): &(u16, u16)| {
        let style = view.front_end().style_at(*x, *y).unwrap();
        style.underline != Underline::None
    };
    cells.filter(is_on).collect()
}

/// The cells of the picture `n` on the screen, from 0.
fn cells(view: &mut EventLoop, n: usize) -> Vec<(u16, u16)> {
    let cells = cells_of(view, n).into_iter();
    cells.map(|(x, y)| (x - 1, y - 1)).collect()
}

/// Set to the character, from anywhere to anywhere.
#[test]
fn a_range_takes_each_formula_whole_or_not_at_all() {
    for text in TEXTS {
        let mut twins = twins(text);
        for from in (0..text.len()).step_by(2) {
            for len in [1, 2, 5, 11, 40] {
                let range = from..(from + len).min(text.len());
                // Marks alone are nothing in the twin and here.
                let wide = twins.widened(range.clone());
                twins.select(range.clone());
                twins.assert_selected(wide, &format!("{range:?}: {text:?}"));
            }
        }
    }
}

#[test]
fn its_cells_are_underlined_while_it_is_selected_and_nothing_else_is() {
    let text = "Of $x$ and $z$ here\n";
    let mut v = twins(text).v;
    let view = &mut v.view;
    assert_eq!(underlined(view), []);
    let [x, z] = [0, 1].map(|n| cells(view, n));
    assert_eq!((x.len(), z.len()), (4, 7));
    for (range, expected) in [
        (0..2, vec![]),
        (0..3, vec![]),
        (0..4, x.clone()),
        (3..6, x.clone()),
        (5..8, x.clone()),
        (6..11, vec![]),
        (7..12, z.clone()),
        (4..12, [x.clone(), z.clone()].concat()),
        (0..text.len(), [x, z].concat()),
    ] {
        mouse_select_common::set(view, range.start, range.end);
        assert_eq!(underlined(view), expected, "{range:?}");
        ok(view, "sel.clear", json!({}));
        assert_eq!(underlined(view), [], "{range:?}: cleared");
    }
}

/// The cursor of the cursor mode, on a formula and beside it. The cursor of
/// the rows underlines nothing.
#[test]
fn its_cells_are_underlined_under_the_column_cursor_alone() {
    for text in TEXTS {
        let mut twins = twins(text);
        twins.assert_same("the cursor of the rows");
        assert_eq!(underlined(&mut twins.v.view), [], "{text:?}");
        for (n, formula) in twins.formulas.clone().into_iter().enumerate() {
            for at in formula.source.clone() {
                put(&mut twins.v, line_and_col(text, at));
                let there = line_and_col(&twins.twin_text, formula.letters.start);
                put(&mut twins.twin, there);
                twins.assert_same(&format!("{at}"));
                let view = &mut twins.v.view;
                let expected = cells(view, n);
                assert_eq!(underlined(view), expected, "{at}: {text:?}");
                assert_eq!(offset(view, text), formula.source.start, "{at}: {text:?}");
            }
        }
        let beside = text.find("so ").or(text.find("one ")).or(text.find("and "));
        if let Some(at) = beside {
            put(&mut twins.v, line_and_col(text, at));
            assert_eq!(underlined(&mut twins.v.view), [], "beside: {text:?}");
        }
        ok(&mut twins.v.view, "view.column", json!({"enabled": false}));
        assert_eq!(underlined(&mut twins.v.view), [], "off: {text:?}");
    }
}

/// Of a link, whose text is underlined, a picture is not but when selected.
#[test]
fn in_a_link_its_cells_are_underlined_while_it_is_selected_as_well() {
    let text = "a [link $x$ to](other.md) it\n";
    let mut v = twins(text).v;
    let view = &mut v.view;
    let x = cells(view, 0);
    let is_on = |view: &mut EventLoop| {
        let on = underlined(view);
        x.iter().filter(|cell| on.contains(cell)).count()
    };
    assert_eq!(is_on(view), 0);
    let at = place(text, "$x$");
    mouse_select_common::set(view, at.start, at.end);
    assert_eq!(is_on(view), 4);
}

/// With the keys: `v` on a formula, on over the text beside it, and back.
#[test]
fn a_selection_by_characters_from_the_cursor_takes_it_whole() {
    for text in TEXTS {
        let mut twins = twins(text);
        for formula in twins.formulas.clone() {
            let (here, there) = (formula.source.start, formula.letters.start);
            for direction in ["next", "prev"] {
                put(&mut twins.v, line_and_col(text, here));
                ok(&mut twins.v.view, "sel.start", json!({"mode": "char"}));
                let got = sel_range(&mut twins.v.view).unwrap();
                let source = (formula.source.start, formula.source.end);
                assert_eq!(got, source, "{text:?}");
                key(&mut twins.v.view, "y");
                let copy = copied().pop().unwrap();
                assert_eq!(copy, text[formula.source.clone()], "{text:?}");

                put(&mut twins.v, line_and_col(text, here));
                put(&mut twins.twin, line_and_col(&twins.twin_text, there));
                twins.ok("sel.start", &json!({"mode": "char"}));
                let word = json!({"target": "word", "direction": direction});
                twins.ok("view.goto", &word);
                let got = sel_range(&mut twins.v.view).unwrap();
                let like = sel_range(&mut twins.twin.view).unwrap();
                // The twin's range may end in the letters of a formula.
                let mut letters = twins.formulas.iter();
                let cut = letters.find(|f| f.letters.start < like.1 && like.1 < f.letters.end);
                let end = cut.map_or_else(|| twins.back(like.1), |f| f.source.end);
                let what = format!("{direction} from {here}: {text:?}");
                assert_eq!(got, (twins.back(like.0), end), "{what}");
                twins.ok("sel.clear", &json!({}));
            }
        }
    }
}

/// Where a row is a line of the file: by lines a selection is the lines, and
/// `Y` copies the one the cursor is on, whatever of it.
#[test]
fn by_lines_it_is_a_part_of_its_line() {
    for text in [TEXTS[0], TEXTS[3], TEXTS[4]] {
        let mut twins = twins(text);
        let kept = json!({"name": "view.join_lines", "value": false});
        twins.ok("config.set", &kept);
        for formula in twins.formulas.clone() {
            let line = whole_lines(text, formula.source.clone());
            put(&mut twins.v, line_and_col(text, formula.source.start));
            put(
                &mut twins.twin,
                line_and_col(&twins.twin_text, formula.letters.start),
            );
            key(&mut twins.v.view, "Y");
            let copy = copied().pop().unwrap();
            assert_eq!(copy, text[line.clone()].trim_end(), "{text:?}");
            twins.ok("sel.start", &json!({"mode": "line"}));
            twins.assert_same("by lines");
            let got = ok(&mut twins.v.view, "sel.get", json!({}))["text"].clone();
            let got = got.as_str().unwrap().trim_end().to_owned();
            assert!(text[line].trim_end().ends_with(&got), "{got:?}: {text:?}");
            assert!(got.contains(&text[formula.source.clone()]), "{got:?}");
            twins.ok("sel.clear", &json!({}));
        }
    }
}

/// A line of the file that is wrapped over three rows, with the formula at each
/// place of the middle one: `V` marks what the row shows, the formula whole,
/// and no more of the line; on the row above it does not mark the formula. `y`
/// copies the whole line.
#[test]
fn by_lines_a_row_of_a_wrapped_line_is_marked_and_the_line_copied() {
    let (above, below) = ("aaaa bbbb cccc dddd", "hhhh iiii");
    for middle in [
        "$x$ eeee ffff gggg",
        "eeee $x$ ffff gggg",
        "eeee ffff gggg $x$",
    ] {
        let text = format!("{above} {middle} {below}\n");
        let mut v = Twins::new(&text, &PICTURES, (20, 10)).v;
        let shown = body(&mut v.view);
        let blank = middle.replace("$x$", "    ");
        let expected = [above, blank.trim_end(), below];
        assert_eq!(
            shown[..3]
                .iter()
                .map(|row| row.trim_end())
                .collect::<Vec<_>>(),
            expected
        );
        for (row, down, selected) in [
            (above, false, above.to_owned()),
            (middle, false, middle.to_owned()),
            (above, true, format!("{above} {middle}")),
        ] {
            put(&mut v, line_and_col(&text, place(&text, row).start));
            key(&mut v.view, "V");
            if down {
                key(&mut v.view, "j");
            }
            let what = format!("{row:?}, down {down}: {text:?}");
            let range = place(&text, &selected);
            assert_eq!(
                sel_range(&mut v.view),
                Some((range.start, range.end)),
                "{what}"
            );
            // The cursor's own cell, in the selection, may be underlined too.
            let lit = underlined_in(&mut v.view, (20, 10));
            for cell in cells(&mut v.view, 0) {
                assert_eq!(lit.contains(&cell), selected.contains('$'), "{what}");
            }
            key(&mut v.view, "y");
            assert_eq!(copied().pop().unwrap(), text, "{what}");
            ok(&mut v.view, "sel.clear", json!({}));
        }
    }
}

/// `count` clicks on one cell, with none before that count.
fn clicks(view: &mut EventLoop, at: (u16, u16), count: usize) {
    let clock = view.front_end_mut();
    clock.advance_clock(MULTI_CLICK_INTERVAL * 2);
    for _ in 0..count {
        click(view, at.0, at.1);
    }
}

/// One click puts the cursor on it, two select it, and three its row.
#[test]
fn a_click_on_any_of_its_cells_is_on_the_formula() {
    for text in TEXTS {
        let mut twins = twins(text);
        for (n, formula) in twins.formulas.clone().into_iter().enumerate() {
            for at in cells_of(&mut twins.v.view, n) {
                let what = format!("{at:?}: {text:?}");
                ok(&mut twins.v.view, "view.column", json!({"enabled": true}));
                clicks(&mut twins.v.view, at, 1);
                let on = offset(&mut twins.v.view, text);
                assert_eq!(on, formula.source.start, "{what}");
                assert_eq!(sel_range(&mut twins.v.view), None, "{what}");
                twins.both(|view| clicks(view, at, 2));
                twins.assert_selected(formula.source.clone(), &format!("twice, {what}"));
                key(&mut twins.v.view, "y");
                let copy = copied().pop().unwrap();
                assert_eq!(copy, text[formula.source.clone()], "{what}");
                twins.ok("sel.clear", &json!({}));
                twins.both(|view| clicks(view, at, 3));
                twins.assert_same(&format!("three times, {what}"));
                twins.ok("sel.clear", &json!({}));
                twins.ok("view.column", &json!({"enabled": false}));
            }
        }
    }
}

/// Every cell of the screen, on a picture or not, is of what the twin has
/// there.
#[test]
fn a_click_beside_it_is_on_the_text() {
    let mut twins = twins(TEXTS[0]);
    twins.ok("view.column", &json!({"enabled": true}));
    for col in 1..=50 {
        twins.both(|view| clicks(view, (col, 2), 1));
        let (here, there) = twins.cursors();
        assert_eq!(here, there, "{col}");
        twins.assert_same(&format!("a click at {col}"));
    }
}

/// From the text to any of its cells and back, and from one to another.
#[test]
fn a_drag_over_any_of_its_cells_takes_it_whole() {
    let text = "Of it $x$ and $z$ here\n";
    let mut twins = twins(text);
    let (of, here) = (place(text, "Of"), place(text, "here"));
    let over = cell_of(&mut twins.v.view, "Of", 0);
    let last = cell_of(&mut twins.v.view, "here", 3);
    let [x, z] = [0, 1].map(|n| twins.formulas[n].source.clone());
    let [on_x, on_z] = [0, 1].map(|n| cells_of(&mut twins.v.view, n));
    let mut drags = Vec::new();
    for at in &on_x {
        drags.push((over, *at, of.start..x.end));
        drags.push((*at, last, x.start..here.end));
        drags.push((*at, on_z[3], x.start..z.end));
    }
    for at in &on_z {
        drags.push((over, *at, of.start..z.end));
        drags.push((*at, last, z.start..here.end));
    }
    // Within one, from its first cell to its last.
    drags.push((on_z[0], on_z[6], z.clone()));
    for (from, to, range) in drags {
        for (from, to) in [(from, to), (to, from)] {
            let what = format!("{from:?} to {to:?}");
            motion(&mut twins.v.view, from, to);
            let got = sel_range(&mut twins.v.view).map(|(start, end)| start..end);
            assert_eq!(got, Some(range.clone()), "{what}");
            release(&mut twins.v.view, from, to);
            let got = sel_range(&mut twins.v.view).map(|(start, end)| start..end);
            assert_eq!(got, Some(range.clone()), "{what}: let go");
            ok(&mut twins.v.view, "sel.clear", json!({}));
        }
    }
}

/// A picture in a link is the link.
#[test]
fn a_click_on_one_in_a_link_follows_it() {
    let text = "a [$x$](other.md) it\n";
    for n in 0..4 {
        let mut v = twins(text).v;
        let view = &mut v.view;
        assert_eq!(current(view), "doc.md", "the premise");
        let at = cells_of(view, 0)[n];
        clicks(view, at, 1);
        assert_eq!(current(view), "other.md", "the cell {n}");
    }
}

fn goto(target: &str, direction: &str) -> Value {
    json!({"target": target, "direction": direction})
}

/// `l` and `h` step over it at once, `w`, `b` and `e` take it for a word, and
/// so do the motions by rows and to the ends of one: each lands where it does
/// among the letters of the twin.
#[test]
fn the_motions_go_over_it_as_over_a_word() {
    for text in TEXTS {
        let mut twins = twins(text);
        let first = text.find(char::is_alphabetic).unwrap();
        let last = text.trim_end_matches(['\n', '|', ' ']).len() - 1;
        for (target, direction) in [
            ("word", "next"),
            ("word_end", "next"),
            ("word", "prev"),
            ("word_end", "prev"),
            ("row", "next"),
            ("row", "prev"),
        ] {
            let what = format!("{target} {direction}: {text:?}");
            let start = if direction == "next" { first } else { last };
            // The columns are those of the pictures, the words are not.
            let mut twins = if target == "row" {
                Twins::new(text, &PICTURES, (60, 16))
            } else {
                Twins::of_letters(text, &PICTURES, (60, 16))
            };
            let there = twins.there(start);
            put(&mut twins.v, line_and_col(text, start));
            put(&mut twins.twin, line_and_col(&twins.twin_text, there));
            for n in 0..14 {
                let (here, there) = twins.cursors();
                assert_eq!(here, there, "{n}, {what}");
                twins.ok("view.goto", &goto(target, direction));
            }
        }
        for direction in ["next", "prev"] {
            let mut seen = [Vec::new(), Vec::new()];
            let start = if direction == "next" { first } else { last };
            let there = twins.there(start);
            put(&mut twins.v, line_and_col(text, start));
            put(&mut twins.twin, line_and_col(&twins.twin_text, there));
            for _ in 0..80 {
                let (here, there) = twins.cursors();
                seen[0].push(here);
                seen[1].push(there);
                twins.ok("view.goto", &goto("char", direction));
            }
            // The twin has a step for each letter.
            seen.iter_mut().for_each(Vec::dedup);
            assert_eq!(seen[0], seen[1], "char {direction}: {text:?}");
            let on = |f: &Formula| seen[0].contains(&f.source.start);
            assert!(twins.formulas.iter().all(on), "the premise: {text:?}");
        }
        for formula in twins.formulas.clone() {
            for target in ["line_start", "line_end"] {
                put(&mut twins.v, line_and_col(text, formula.source.start));
                put(
                    &mut twins.twin,
                    line_and_col(&twins.twin_text, formula.letters.start),
                );
                twins.ok("view.goto", &json!({"target": target}));
                let (here, there) = twins.cursors();
                assert_eq!(here, there, "{target}: {text:?}");
            }
        }
    }
}

/// While its source is shown the range is the reader's own.
#[test]
fn a_range_in_the_source_is_the_formula_while_the_picture_is_shown() {
    let text = "Of $x + y$ here\n";
    let given = Pictures::default();
    let mut v = drawn_copy_common::pictured(text, (60, 16), &given);
    let view = &mut v.view;
    mouse_select_common::set(view, 5, 7);
    assert_eq!(sel_range(view), Some((5, 7)));
    given.put(&in_line("x + y"), (4, 1));
    given.size(view.session_mut());
    settle(view);
    assert_eq!(sel_range(view), Some((3, 10)), "it came");
    assert_eq!(underlined(view), cells(view, 0));
    key(view, "=");
    settle(view);
    assert_eq!(sel_range(view), Some((5, 7)), "as written");
}

/// A row of a cell that is wrapped, also where it ends with a picture: what
/// comes after that is on the next row.
#[test]
fn by_lines_a_row_of_a_cell_ends_with_the_picture_it_ends_with() {
    let text = "| one two three $x$ four five six $z$ | b |\n|---|---|\n| c | d |\n";
    let mut found = 0;
    for width in [18, 20, 24, 26, 28, 30, 34] {
        let mut twins = Twins::new(text, &PICTURES, (width, 14));
        for word in ["one", "three", "$x$", "four", "six", "$z$"] {
            let at = place(text, word).start;
            let there = line_and_col(&twins.twin_text, twins.there(at));
            put(&mut twins.v, line_and_col(text, at));
            put(&mut twins.twin, there);
            twins.ok("sel.start", &json!({"mode": "line"}));
            let (start, end) = sel_range(&mut twins.twin.view).unwrap();
            let range = twins.widened(twins.back(start)..twins.back(end));
            found += usize::from(&text[range.clone()] == "three $x$");
            twins.assert_selected(range, &format!("{word}, {width} wide"));
            twins.ok("sel.clear", &json!({}));
        }
    }
    assert!(found > 0, "the premise");
}

/// The line of the file, also where a formula goes on in the next one.
#[test]
fn yanked_as_a_line_it_is_the_one_line_of_the_file() {
    let text = "one $a\nb$ two\nthree\n";
    let given = Pictures::default();
    given.put(&in_line("a b"), (4, 1));
    for join in [true, false] {
        let mut v = pictured(text, (40, 10), &given);
        let set = json!({"name": "view.join_lines", "value": join});
        ok(&mut v.view, "config.set", set);
        settle(&mut v.view);
        assert_eq!(pictures_on(&mut v.view).len(), 1, "the premise");
        for (word, line) in [("one", "one $a"), ("$a", "one $a"), ("two", "b$ two")] {
            put(&mut v, line_and_col(text, place(text, word).start));
            key(&mut v.view, "Y");
            let copied = copied().pop().unwrap();
            assert_eq!(copied.trim_end(), line, "on {word:?}, joined: {join}");
        }
    }
}

#[test]
fn a_triple_click_takes_the_row_of_the_cell_with_the_picture_at_its_end() {
    let text = "| one two three $x$ four five six $z$ | b |\n|---|---|\n| c | d |\n";
    let mut twins = Twins::new(text, &PICTURES, (18, 14));
    let view = &mut twins.v.view;
    let shown = body(view);
    let row = shown.iter().position(|row| row.contains("three")).unwrap();
    let col = shown[row].find("three").unwrap() + 1;
    let (col, row) = (u16::try_from(col).unwrap(), u16::try_from(row).unwrap() + 2);
    clicks(view, (col, row), 3);
    let (start, end) = sel_range(view).unwrap();
    assert_eq!(&text[start..end], "three $x$");
}
