//! A picture within a line of text is shown over its cells in the line and over
//! no others (markdown 6, room-in-a-line): wrapped, in every kind of text,
//! scrolled down and sideways, and under whatever is drawn over the document.
//! The tests give the pictures.

mod draw_common;
mod drawn_copy_common;
mod inline_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::pictured;
use inline_common::*;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::json;

const PICTURES: [(&str, u16); 4] = [("x", 4), ("y+1", 1), ("z", 7), ("\\frac{a}{b}", 2)];

const PARAGRAPH: &str = "Of $x$ and ($y+1$), it is $z$ or so with $x$ and\n\
    *all $\\frac{a}{b}$* of it, **$z$**.\n";

const TABLE: &str = "\
| name | what $y+1$ is |
|:--|--:|
| $x$ | the one that is first in $z$ and ($x$) |
| a $\\frac{a}{b}$ | *so it is $z$* |
";

/// The rows of the document on the screen, without the blanks at their ends.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let rows = body(view).into_iter();
    rows.map(|row| row.trim_end().to_owned()).collect()
}

fn paragraphs(count: usize) -> String {
    (0..count).map(|n| format!("line {n}\n\n")).collect()
}

/// All of the picture of `tex` within a line, `cols` columns wide.
fn all_of(tex: &str, at: (u16, u16), cols: u16) -> OnScreen {
    whole(&in_line(tex), at, (cols, 1))
}

#[test]
fn a_picture_is_over_its_place_in_the_line() {
    let given = Pictures::default();
    given.put(&in_line("x"), (4, 1));
    given.put(&in_line("y"), (2, 1));
    let mut v = pictured("so $x$ is ($y$), and\nthen $x$\n", (40, 12), &given);
    let view = &mut v.view;
    let expected = [
        all_of("x", (3, 1), 4),
        all_of("y", (12, 1), 2),
        all_of("x", (26, 1), 4),
    ];
    assert_eq!(rows(view)[0], "so      is (  ), and then");
    assert_eq!(pictures_on(view), expected);
    resize(view, 20, 12);
    settle(view);
    assert_eq!(rows(view)[..2], ["so      is (  ), and", "then"]);
    let expected = [
        all_of("x", (3, 1), 4),
        all_of("y", (12, 1), 2),
        all_of("x", (5, 2), 4),
    ];
    assert_eq!(pictures_on(view), expected);
}

/// The same TeX in a block and in a line has two pictures.
#[test]
fn a_block_and_a_line_with_the_same_formula_have_a_picture_each() {
    let given = Pictures::of([("x", (6, 2))]);
    given.put(&in_line("x"), (3, 1));
    let text = "so $x$\n\n$$x$$\n\nand\n$$x$$\nin $x$\n";
    let mut v = pictured(text, (40, 14), &given);
    let expected = [
        all_of("x", (3, 1), 3),
        whole("x", (1, 3), (6, 2)),
        whole("x", (1, 7), (6, 2)),
        all_of("x", (3, 9), 3),
    ];
    assert_eq!(pictures_on(&mut v.view), expected);
}

/// `lines` with `first` before the first and `others` before the others.
fn inside(lines: &str, first: &str, others: &str) -> String {
    let lines = lines.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
        .collect()
}

#[test]
fn each_picture_is_over_its_cells_in_every_kind_of_text() {
    let mut texts = vec![
        format!("# A $x$ of $y+1$\n\nand $z$\n\n{PARAGRAPH}"),
        "a [link $x$ to](other.md) and [$z$](third.md)\n".into(),
    ];
    for text in [PARAGRAPH, TABLE] {
        for (first, others) in [
            ("", ""),
            ("- ", "  "),
            ("> ", "> "),
            ("- > ", "  > "),
            ("a[^1]\n\n[^1]: ", "    "),
        ] {
            texts.push(inside(text, first, others));
        }
    }
    for text in texts {
        let mut twins = Twins::new(&text, &PICTURES, (90, 24));
        for width in [90, 46, 30, 18] {
            twins.ok("view.resize", &json!({"width": width, "height": 24}));
            twins.assert_same(&format!("{width} wide"));
            let value = json!({"name": "view.join_lines", "value": false});
            twins.ok("config.set", &value);
            twins.assert_same(&format!("{width} wide, lines not joined"));
            let value = json!({"name": "view.join_lines", "value": true});
            twins.ok("config.set", &value);
        }
    }
}

/// Row by row, with pictures on the first row and the last.
#[test]
fn scrolled_by_a_row_each_goes_with_its_line() {
    let text = format!("{}{PARAGRAPH}\n{TABLE}\n{}", paragraphs(5), paragraphs(5));
    let mut twins = Twins::new(&text, &PICTURES, (34, 9));
    let mut seen = 0;
    for _ in 0..34 {
        seen += pictures_on(&mut twins.v.view).len();
        twins.assert_same("scrolled down");
        twins.ok("view.scroll", &json!({"unit": "line", "count": 1}));
    }
    assert!(seen > 30, "the premise: {seen}");
}

/// A pane and line numbers at the left of the text.
#[test]
fn what_stands_left_of_the_text_moves_its_pictures() {
    let text = format!("# One\n\n{PARAGRAPH}\n{TABLE}");
    let mut twins = Twins::new(&text, &PICTURES, (90, 24));
    let value = json!({"name": "view.line_numbers", "value": true});
    twins.ok("config.set", &value);
    twins.assert_same("line numbers");
    twins.ok("pane.toggle", &json!({"name": "toc"}));
    twins.assert_same("a pane");
}

/// The first column stays, with its pictures; those of the others go under it
/// and out at the right.
#[test]
fn in_a_table_scrolled_sideways_a_picture_is_cut_where_the_text_is() {
    let words = "words that make it wide ".repeat(3);
    let text = format!(
        "| $x$ | b | c |\n|---|---|---|\n| d $y+1$ | {words}$z$ {words} | $z$ |\n| $z$ | $x$ | e |\n"
    );
    let mut twins = Twins::new(&text, &PICTURES, (40, 12));
    twins.ok("view.wrap", &json!({"enabled": false}));
    twins.assert_same("the premise");
    let mut parts = 0;
    let mut hidden = 0;
    for offset in (0..150).chain([149, 90, 73, 0]) {
        twins.ok("view.hscroll", &json!({"offset": offset}));
        twins.assert_same(&format!("scrolled by {offset}"));
        for picture in pictures_on(&mut twins.v.view) {
            let cols = PICTURES.iter().find(|(tex, _)| in_line(tex) == picture.tex);
            let is_part = picture.part[2] < cols.unwrap().1;
            parts += usize::from(is_part);
            hidden += usize::from(is_part && picture.part[0] > 0);
        }
    }
    assert!(
        hidden > 5 && parts > hidden + 5,
        "the premise: {hidden} of {parts}"
    );
}

/// Which columns of the picture are seen.
#[test]
fn of_a_picture_that_is_cut_the_right_part_is_shown() {
    // One blank, the picture, one blank and the bar, and then `b` from 9 on.
    let text = "| $x$ | b |\n|---|---|\n| $x$ | $wide$ |\n";
    let mut twins = Twins::new(text, &[("x", 6), ("wide", 60)], (30, 8));
    let first = |y| all_of("x", (1, y), 6);
    let wide = |x: u16, left: u16, cols: u16| OnScreen {
        tex: in_line("wide"),
        at: (x, 3),
        part: [left, 0, cols, 1],
    };
    for (offset, cut) in [
        (0, wide(10, 0, 20)),
        (1, wide(9, 0, 21)),
        (2, wide(9, 1, 21)),
        (12, wide(9, 11, 21)),
        (0, wide(10, 0, 20)),
    ] {
        twins.ok("view.hscroll", &json!({"offset": offset}));
        assert_eq!(info(&mut twins.v.view)["hscroll"], offset, "the premise");
        let expected = [first(1), first(3), cut];
        let shown = pictures_on(&mut twins.v.view);
        assert_eq!(shown, expected, "scrolled by {offset}");
        twins.assert_same(&format!("scrolled by {offset}"));
    }
}

/// The lists of the prompts, the labels of the hints and the help.
#[test]
fn what_is_drawn_over_the_document_is_over_its_pictures() {
    let link = "go [$z$ on](other.md) or [to $x$](third.md) $z$\n\n";
    let plain = "so $x$ and $z$ it is\n\n".repeat(12);
    let text = format!("# QU1\n\n{link}{PARAGRAPH}\n## QU2\n\n{plain}");
    let mut twins = Twins::new(&text, &PICTURES, (60, 15));
    twins.assert_same("the premise");
    let before = pictures_on(&mut twins.v.view);
    // The files and the commands they list are the same in both.
    for kind in ["command", "headings", "search"] {
        twins.ok("prompt.open", &json!({"kind": kind}));
        twins.assert_shows(kind, false);
        let insert = json!({"action": "insert", "text": "QU"});
        twins.ok("prompt.edit", &insert);
        if kind == "headings" {
            let shown = pictures_on(&mut twins.v.view);
            assert_ne!(shown, before, "the premise: the list is over some");
        }
        twins.assert_shows(&format!("{kind}, typed"), false);
        twins.ok("prompt.abort", &json!({}));
        assert_eq!(pictures_on(&mut twins.v.view), before, "{kind}, gone");
    }
    twins.ok("hints.show", &json!({}));
    let shown = pictures_on(&mut twins.v.view);
    assert_ne!(shown, before, "the premise: labels are over some");
    twins.assert_shows("hints", false);
    twins.ok("hints.cancel", &json!({}));
    assert_eq!(pictures_on(&mut twins.v.view), before, "no hints");
    twins.ok("help.open", &json!({}));
    assert_eq!(pictures_on(&mut twins.v.view), [], "the help");
    twins.ok("nav.back", &json!({}));
    assert_eq!(pictures_on(&mut twins.v.view), before, "and back");
}

/// The size alone makes the place, as wide as it says; the source is gone.
#[test]
fn a_picture_that_comes_and_one_that_changes_make_their_place() {
    let given = Pictures::default();
    let mut v = pictured("so $x$ is\n", (40, 12), &given);
    let view = &mut v.view;
    assert_eq!(rows(view)[0], "so $x$ is");
    given.put_size(&in_line("x"), (5, 1));
    given.size(view.session_mut());
    settle(view);
    assert_eq!(rows(view)[0], "so       is", "its size");
    assert_eq!(pictures_on(view), []);
    given.put(&in_line("x"), (5, 1));
    given.size(view.session_mut());
    settle(view);
    assert_eq!(pictures_on(view), [all_of("x", (3, 1), 5)]);
    given.put(&in_line("x"), (2, 1));
    given.size(view.session_mut());
    settle(view);
    assert_eq!(rows(view)[0], "so    is", "another");
    assert_eq!(pictures_on(view), [all_of("x", (3, 1), 2)]);
    given.put(&in_line("x"), (2, 2));
    given.size(view.session_mut());
    settle(view);
    assert_eq!(rows(view)[0], "so $x$ is", "two rows are none of a line");
    assert_eq!(pictures_on(view), []);
}

/// Pictures come for the text above the screen, on it and under it: the rows
/// above have other heights then, and the reader sees the same text at the top.
#[test]
fn pictures_that_come_leave_the_text_at_the_top_of_the_screen() {
    let some = "and so it is with $x$ and with $z$ as well\n\n".repeat(6);
    let text = format!("{some}{}{some}", paragraphs(12));
    for on in [false, true] {
        let given = Pictures::default();
        let mut v = pictured(&text, (24, 10), &given);
        let view = &mut v.view;
        ok(view, "view.column", json!({"enabled": on}));
        // `line 3`, with `line 0` four paragraphs down from the last of some.
        ok(view, "view.cursor", json!({"line": 19}));
        ok(view, "view.goto", json!({"target": "line", "value": 21}));
        let above = top(view);
        let first = rows(view)[0].clone();
        let at = cursor(view);
        assert!(first.is_empty() || first.starts_with("line"), "{first:?}");
        for (tex, cols) in [("x", 20), ("z", 23), ("x", 1)] {
            given.put(&in_line(tex), (cols, 1));
            given.size(view.session_mut());
            settle(view);
            let what = format!("{tex} of {cols}, the cursor mode {on}");
            assert_ne!(top(view), above, "{what}: the premise");
            assert_eq!(rows(view)[0], first, "{what}");
            assert_eq!(cursor(view), at, "{what}");
        }
    }
}

/// One wider than the line, and where no picture is given.
#[test]
fn one_that_does_not_fit_its_line_is_its_source_until_it_does() {
    let mut twins = Twins::new("it is $wide$ so\n", &[("wide", 30)], (40, 10));
    twins.assert_same("wide enough");
    let view = &mut twins.v.view;
    resize(view, 29, 10);
    settle(view);
    assert_eq!(rows(view)[0], "it is $wide$ so");
    assert_eq!(pictures_on(view), []);
    resize(view, 30, 10);
    settle(view);
    assert_eq!(pictures_on(view), [all_of("wide", (0, 2), 30)]);
    assert_eq!(rows(view)[..3], ["it is", "", "so"]);
}

/// `=`, which shows the document as written, and `view.draw`.
#[test]
fn as_written_and_with_nothing_drawn_a_line_is_its_source() {
    let mut twins = Twins::new("so $x$ is\n", &PICTURES, (40, 10));
    let shown = [all_of("x", (3, 1), 4)];
    for _ in 0..2 {
        twins.assert_same("drawn");
        let view = &mut twins.v.view;
        assert_eq!(pictures_on(view), shown);
        key(view, "=");
        settle(view);
        assert_eq!(pictures_on(view), [], "as written");
        assert_eq!(rows(view)[0], "so $x$ is", "as written");
        key(view, "=");
        settle(view);
        assert_eq!(pictures_on(view), shown);
        set_draw(view, false);
        settle(view);
        assert_eq!(pictures_on(view), [], "view.draw");
        assert_eq!(rows(view)[0], "so $x$ is", "view.draw");
        set_draw(view, true);
        settle(view);
    }
}

/// The record of a row shows what the row has: a picture or the source, but no
/// blank.
#[test]
fn in_the_record_of_a_row_no_formula_is_missing() {
    let text = "| name | b |\n|---|---|\n| so $x$ | the $z$ |\n";
    let mut twins = Twins::new(text, &PICTURES, (40, 10));
    twins.ok("view.cursor", &json!({"line": 3}));
    let view = &mut twins.v.view;
    ok(view, "view.record", json!({"enabled": true}));
    settle(view);
    let rows = rows(view);
    assert!(rows[0].starts_with("name │ so"), "the premise: {rows:?}");
    let shown = pictures_on(view);
    for (row, tex) in ["x", "z"].into_iter().enumerate() {
        let source = rows[row].contains(&in_line(tex));
        let picture = shown.iter().any(|picture| picture.tex == in_line(tex));
        assert!(source != picture, "{tex}: {rows:?}, {shown:?}");
    }
    ok(view, "view.record", json!({"enabled": false}));
    settle(view);
    twins.assert_same("the table again");
}

/// A wide character has two cells, beside a picture and half behind the edge
/// that both are cut at.
#[test]
fn beside_wide_characters_each_picture_is_over_its_cells() {
    let words = "日本語日本語日$z$日$x$日$y+1$日$y+1$日 words that go on and $z$日";
    let table =
        format!("| $x$ 日$x$本 | {words} | $x$日$x$ |\n|---|--:|:-:|\n| $z$日 | $x$ | 日 |\n");
    for text in ["so 日$x$本 日本$z$ is\n\n> 日 $y+1$日\n", &table] {
        for width in [27, 30, 31] {
            let mut twins = Twins::new(text, &PICTURES, (width, 12));
            twins.assert_same(&format!("{width} wide"));
            for offset in 0..90 {
                twins.ok("view.hscroll", &json!({"offset": offset}));
                twins.assert_same(&format!("{width} wide, scrolled by {offset}"));
            }
        }
    }
}

/// The text of a link is not all of one look, and of a picture is a run of its
/// own: a label is over what follows the first cell.
#[test]
fn a_label_of_two_letters_has_both_whatever_the_link_begins_with() {
    let links = |inside: &str| -> String {
        let link = |n: usize| format!("[{inside}](a{n}.md) and on [{inside}](b{n}.md)\n\n");
        (0..60).map(link).collect()
    };
    for inside in ["$y+1$ on", "$y+1$-$y+1$", "$y+1$", "$x$"] {
        let mut twins = Twins::new(&links(inside), &PICTURES, (60, 30));
        twins.ok("hints.show", &json!({}));
        twins.assert_shows(&format!("hints on {inside}"), false);
    }
    let [mixed, plain] = ["*a* b", "a b"].map(|inside| {
        let mut v = pictured(&links(inside), (60, 30), &Pictures::default());
        ok(&mut v.view, "hints.show", json!({}));
        settle(&mut v.view);
        rows(&mut v.view)
    });
    let is_label = |c: char| c.is_ascii_lowercase();
    assert!(plain[0].starts_with(is_label), "{plain:#?}");
    assert_eq!(plain[0].find(" and"), Some(3), "the premise: {plain:#?}");
    assert!(!plain[0].starts_with("a b"), "the premise: {plain:#?}");
    assert_eq!(mixed, plain);
}

/// As the letters are reversed.
#[test]
fn of_the_link_that_has_the_focus_the_pictures_are_underlined() {
    let text = "so [$y+1$](a.md) and [$x$ it $z$](b.md) $x$ on\n\n\
        | a | b |\n|---|---|\n| [$x$](c.md) | [d](d.md) $x$ |\n";
    let mut twins = Twins::new(text, &PICTURES, (60, 12));
    twins.assert_same("no focus");
    for n in 0..4 {
        twins.both(|view| key(view, "tab"));
        let cells = (1..11).flat_map(|y| (0..60).map(move |x| (x, y)));
        let view = twins.twin.view.front_end();
        let lit = |(x, y)| view.style_at(x, y).unwrap().reverse;
        assert!(cells.filter(|at| lit(*at)).count() > 0, "the premise");
        twins.assert_same(&format!("the link {n}"));
    }
}
