//! Shared by the tests of a picture within a line of text in the viewer
//! (markdown 6, room-in-a-line). Such a picture is one word of its line, so a
//! document with some is shown as one with as many letters in the place of each
//! formula, its twin: two viewers are given the same commands and compared cell
//! by cell.
//!
//! A test program that uses this has `draw_common`, `mouse_common`,
//! `mouse_select_common` and `drawn_copy_common` at its root.
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::ops::Range;

use pathlamp_tui::view::{render_screen, text_lines};
use pathlamp_tui::{EventLoop, Viewing};
use ratatui::style::Modifier;
use serde_json::{Value, json};

use crate::draw_common::*;
use crate::drawn_copy_common::{blocks, pictured};
use crate::mouse_select_common::sel_range;

/// The letter in the place of a cell of a picture: one column wide, and in
/// nothing else the viewer shows.
pub const FILL: char = 'ᐁ';

/// A formula within a line.
#[derive(Debug, Clone)]
pub struct Formula {
    /// Its source, the dollar signs included.
    pub source: Range<usize>,
    /// The letters of the twin.
    pub letters: Range<usize>,
    /// As [`OnScreen`] has it.
    pub name: String,
}

pub struct Twins {
    /// The viewer with pictures.
    pub v: Viewer,
    pub twin: Viewer,
    pub text: String,
    pub twin_text: String,
    pub formulas: Vec<Formula>,
}

/// The formulas `$…$` of `text`, not those in `$$` or a fence, and the text of
/// the twin with the letters.
fn replaced(text: &str, cols: impl Fn(&str) -> u16) -> (String, Vec<Formula>) {
    let within = |block: &Range<usize>| {
        let source = &text[block.clone()];
        source.starts_with('$') && !source.starts_with("$$")
    };
    let (mut twin, mut at) = (String::new(), 0);
    let mut formulas = Vec::new();
    for source in blocks(text).into_iter().filter(within) {
        twin.push_str(&text[at..source.start]);
        at = source.end;
        let tex = &text[source.start + 1..source.end - 1];
        let start = twin.len();
        twin.extend((0..cols(tex)).map(|_| FILL));
        formulas.push(Formula {
            source,
            letters: start..twin.len(),
            name: in_line(tex),
        });
    }
    twin.push_str(&text[at..]);
    (twin, formulas)
}

impl Twins {
    /// Viewers of `text`, whose formulas have pictures of so many columns by
    /// their TeX, `width` by `height`.
    pub fn new(text: &str, pictures: &[(&str, u16)], size: (u16, u16)) -> Twins {
        Twins::beside(text, pictures, &Pictures::default(), size)
    }

    /// The same with one letter for each formula. In a word of several the
    /// cursor has places that a picture has not, so by words only these go
    /// alike; the screens do not.
    pub fn of_letters(text: &str, pictures: &[(&str, u16)], size: (u16, u16)) -> Twins {
        Twins::lettered(text, pictures, &Pictures::default(), size, |_| 1)
    }

    /// As [`Twins::new`], with the pictures `others` of what is on lines of its
    /// own in both.
    pub fn beside(
        text: &str,
        pictures: &[(&str, u16)],
        others: &Pictures,
        size: (u16, u16),
    ) -> Twins {
        Twins::lettered(text, pictures, others, size, |cols| cols)
    }

    fn lettered(
        text: &str,
        pictures: &[(&str, u16)],
        given: &Pictures,
        size: (u16, u16),
        letters: impl Fn(u16) -> u16,
    ) -> Twins {
        let cols = |tex: &str| {
            let found = pictures.iter().find(|(of, _)| in_line(of) == in_line(tex));
            found.unwrap_or_else(|| panic!("no picture of {tex:?}")).1
        };
        let (twin_text, formulas) = replaced(text, |tex| letters(cols(tex)));
        for (tex, cols) in pictures {
            given.put(&in_line(tex), (*cols, 1));
        }
        Twins {
            v: pictured(text, size, given),
            twin: pictured(&twin_text, size, given),
            text: text.to_owned(),
            twin_text,
            formulas,
        }
    }

    /// Has both do it.
    pub fn both(&mut self, mut act: impl FnMut(&mut EventLoop)) {
        for v in [&mut self.v, &mut self.twin] {
            act(&mut v.view);
            settle(&mut v.view);
        }
    }

    pub fn ok(&mut self, method: &str, params: &Value) {
        self.both(|view| {
            ok(view, method, params.clone());
        });
    }

    /// The offset of the twin for one of the text; within a formula that of its
    /// first letter.
    pub fn there(&self, at: usize) -> usize {
        let before = self.formulas.iter().rev().find(|f| f.source.start <= at);
        match before {
            Some(f) if at < f.source.end => f.letters.start,
            Some(f) => f.letters.end + (at - f.source.end),
            None => at,
        }
    }

    /// The offset of the text for one of the twin; for a letter that of its
    /// formula's start.
    pub fn back(&self, at: usize) -> usize {
        let before = self.formulas.iter().rev().find(|f| f.letters.start <= at);
        match before {
            Some(f) if at < f.letters.end => f.source.start,
            Some(f) => f.source.end + (at - f.letters.end),
            None => at,
        }
    }

    /// `range` with all of every formula it has a part of.
    pub fn widened(&self, range: Range<usize>) -> Range<usize> {
        let sources = self.formulas.iter().map(|f| f.source.clone());
        let touched = sources.filter(|s| s.start < range.end && range.start < s.end);
        touched.fold(range.clone(), |all, s| {
            all.start.min(s.start)..all.end.max(s.end)
        })
    }

    /// Selects `range` of the text, and all of what the twin has for it with
    /// its formulas whole.
    pub fn select(&mut self, range: Range<usize>) {
        let wide = self.widened(range.clone());
        let twin = self.there(wide.start)..self.there(wide.end);
        for (v, range) in [(&mut self.v, range), (&mut self.twin, twin)] {
            crate::mouse_select_common::set(&mut v.view, range.start, range.end);
        }
    }

    /// Where the column cursor is in the text and, as its offset there, in the
    /// twin.
    pub fn cursors(&mut self) -> (usize, usize) {
        let here = offset(&mut self.v.view, &self.text);
        let there = offset(&mut self.twin.view, &self.twin_text);
        (here, self.back(there))
    }

    /// Checks that the document is shown as in the twin: each picture over the
    /// letters that are to be seen, with the part that belongs there, a blank
    /// in each of its cells, and all other cells the same. The cells of a
    /// picture are underlined where any of its letters is selected or under
    /// the cursor, and no others are that the twin's are not.
    #[track_caller]
    pub fn assert_same(&mut self, what: &str) {
        self.assert_shows(what, true);
    }

    /// The same, the look of the cells beside the pictures only with `looks`:
    /// what is drawn over a text keeps some of its look, and a picture has
    /// none.
    #[track_caller]
    pub fn assert_shows(&mut self, what: &str, looks: bool) {
        let pictures = pictures_on(&mut self.v.view);
        let [is, twin] = [&mut self.v, &mut self.twin].map(|v| {
            let view = v.view.view_mut();
            render_screen(view, view.size().unwrap()).buffer
        });
        let (rows, like) = (text_lines(&is), text_lines(&twin));
        let what = format!("{what}: {:?}\nis   {rows:#?}\ntwin {like:#?}", self.text);
        assert_eq!(is.area, twin.area, "{what}");
        let mut covered: BTreeSet<(u16, u16)> = BTreeSet::new();
        for picture in &pictures {
            let (x, y) = picture.at;
            let [left, above, cols, high] = picture.part;
            assert_eq!((above, high), (0, 1), "one row: {picture:?}, {what}");
            // The runs of letters of the twin that go on to the left and the
            // right of it are the rest of it, where they are not cut.
            let whole = self.formulas.iter().find(|f| f.name == picture.tex);
            let whole = whole.unwrap_or_else(|| panic!("{picture:?}, {what}"));
            let whole = whole.letters.len() / FILL.len_utf8();
            assert!(usize::from(left + cols) <= whole, "{picture:?}, {what}");
            let mut want = false;
            for x in x..x + cols {
                assert!(covered.insert((x, y)), "two at {x}, {y}: {what}");
                want |= twin[(x, y)].modifier.contains(Modifier::REVERSED);
            }
            let lit = is[(x, y)].modifier.contains(Modifier::UNDERLINED);
            assert_eq!(lit, want, "underlined: {picture:?}, {what}");
        }
        // Not the breadcrumbs and the status line, which tell the offsets.
        for (x, y) in (1..is.area.height - 1).flat_map(|y| (0..is.area.width).map(move |x| (x, y)))
        {
            let (cell, want) = (&is[(x, y)], &twin[(x, y)]);
            let is_covered = covered.contains(&(x, y));
            let is_letter = want.symbol().starts_with(FILL);
            assert_eq!(is_covered, is_letter, "a picture at {x}, {y}: {what}");
            if is_covered {
                assert_eq!(cell.symbol(), " ", "at {x}, {y}: {what}");
                continue;
            }
            assert_eq!(cell.symbol(), want.symbol(), "at {x}, {y}: {what}");
            assert!(!looks || cell == want, "the look of {x}, {y}: {what}");
        }
    }

    /// Checks what is selected in the text: `range`, copied to the letter and
    /// painted as in the twin.
    #[track_caller]
    pub fn assert_selected(&mut self, range: Range<usize>, what: &str) {
        let got = sel_range(&mut self.v.view).map(|(start, end)| start..end);
        let said = got.clone().map(|range| &self.text[range]);
        assert_eq!(said, Some(&self.text[range.clone()]), "{what}");
        assert_eq!(got, Some(range.clone()), "{what}");
        let text = ok(&mut self.v.view, "sel.get", json!({}))["text"].clone();
        assert_eq!(text, self.text[range], "{what}");
        self.assert_same(what);
    }
}

/// The offset in `text` of the column cursor of `view`.
pub fn offset(view: &mut EventLoop, text: &str) -> usize {
    let at = ok(view, "view.cursor", json!({}));
    let number = |name: &str| usize::try_from(at[name].as_u64().unwrap()).unwrap();
    let (line, col) = (number("line"), number("col"));
    let start: usize = text
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    let mut chars = text[start..].char_indices();
    let last = text.len() - start;
    start + chars.nth(col - 1).map_or(last, |(at, _)| at)
}

/// The line and the column, in characters and from 1, of the offset `at` of
/// `text`.
pub fn line_and_col(text: &str, at: usize) -> (usize, usize) {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    let col = text[start..at].chars().count() + 1;
    (text[..at].matches('\n').count() + 1, col)
}

/// The place of `needle`, which is in `text` once.
#[track_caller]
pub fn place(text: &str, needle: &str) -> Range<usize> {
    assert_eq!(text.matches(needle).count(), 1, "{needle:?} in {text:?}");
    let at = text.find(needle).unwrap();
    at..at + needle.len()
}

/// The 1-based cells of the picture `n` on the screen.
pub fn cells_of(view: &mut EventLoop, n: usize) -> Vec<(u16, u16)> {
    let picture = nth_picture(view, n);
    let ((x, y), [_, _, cols, _]) = (picture.at, picture.part);
    (x..x + cols).map(|x| (x + 1, y + 1)).collect()
}
