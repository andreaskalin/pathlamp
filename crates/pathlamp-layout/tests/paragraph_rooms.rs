//! A `$$…$$` on lines of its own in a paragraph that has a picture is laid out
//! as the room of the picture (markdown 6, formula-in-a-paragraph): the text
//! above it ends where the room begins and goes on under it, with no blank row
//! between. The rows of the room stand for the formula with its marks, those of
//! the text for the text. Where a formula stands is said by its place in the
//! block (`DrawnId::span`), counted from where the block's source begins.

mod common;
mod inline_common;
mod picture_common;

use common::{doc, text, texts, width};
use inline_common::within_lines;
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, Line, PictureRow, Run, Runs, layout};
use pathlamp_model::Document;
use pathlamp_text::width_of;
use picture_common::Piece::{Formula, Text};
use picture_common::{CONTEXTS, PARAGRAPHS, Piece, inside, paragraph, sized, standing};
use proptest::prelude::*;

/// The size of the picture `n` of a paragraph: some rows, one row, and wider
/// than the window.
const SIZES: [(u16, u16); 3] = [(10, 3), (4, 1), (70, 2)];

fn joining(join_lines: bool) -> LayoutOptions {
    LayoutOptions {
        join_lines,
        ..LayoutOptions::default()
    }
}

fn lay(d: &Document, w: usize, options: &LayoutOptions) -> Layout {
    layout(d, w, options, Glyphs::Unicode)
}

/// `options` with a picture for each of the formulas `which` of `d` that stand
/// on lines of their own, the sizes in turn.
fn with(d: &Document, which: &[usize], mut options: LayoutOptions) -> LayoutOptions {
    for (n, (id, _)) in standing(d).into_iter().enumerate() {
        if which.contains(&n) {
            let (cols, rows) = SIZES[n % SIZES.len()];
            options.drawings.insert(id, sized(cols, rows));
        }
    }
    options
}

/// Checks that `md`, whose only paragraph with formulas is written of `pieces`,
/// has in the place of each formula the rows of its picture, `before` in front
/// of the first row of the paragraph and `under` in front of the others, and
/// that all else of it is as it is without pictures, a row to a line.
#[track_caller]
fn assert_pieces(md: &str, pieces: &[Piece], (before, under): (&str, &str), what: &str) {
    let d = doc(md);
    let formulas = standing(&d);
    let count = pieces.iter().filter(|p| matches!(p, Formula(_))).count();
    assert_eq!(formulas.len(), count, "{what}: the premise");
    let id = &formulas[0].0.block;
    let own = |line: &&Line| line.block == *id && line.source.start != line.source.end;
    let plain = lay(&d, 40, &joining(false));
    // The rows of the text there, one to a line.
    let shows_formula = |line: &&Line| {
        let (start, end) = (line.source.start.offset, line.source.end.offset);
        let mut sources = formulas.iter().map(|(_, source)| source);
        sources.any(|source| start < source.end && source.start < end)
    };
    let written = plain.lines.iter().filter(own).filter(|l| !shows_formula(l));
    for join_lines in [true, false] {
        let what = format!("{what}, joined {join_lines}");
        let all: Vec<usize> = (0..count).collect();
        let options = with(&d, &all, joining(join_lines));
        let l = lay(&d, 40, &options);
        let what = format!("{what}: {:#?}", texts(&l));
        let first = l.lines.iter().position(|line| own(&line)).unwrap();
        let mut at = first;
        let mut rows = written.clone();
        let mut nth = 0;
        for piece in pieces {
            let prefix = |at: usize| if at == first { before } else { under };
            if let Text(_) = piece {
                assert_eq!(Some(&l.lines[at]), rows.next(), "{what}: row {at}");
                assert!(text(&l.lines[at]).starts_with(prefix(at)), "{what}");
                at += 1;
                continue;
            }
            let (of, source) = &formulas[nth];
            let (cols, high) = SIZES[nth % SIZES.len()];
            nth += 1;
            for row in 0..usize::from(high) {
                let what = format!("{what}: row {at}");
                let line = &l.lines[at];
                let col = width_of(prefix(at), Default::default()) + 1;
                let blank = " ".repeat(usize::from(cols) + 2);
                assert_eq!(text(line), format!("{}{blank}", prefix(at)), "{what}");
                let picture = PictureRow {
                    of: of.clone(),
                    col,
                    row,
                };
                assert_eq!(line.picture, Some(picture), "{what}");
                assert_eq!((line.block.as_str(), line.row), (&**id, None), "{what}");
                let shown = line.source.start.offset..line.source.end.offset;
                assert_eq!(shown, *source, "{what}");
                for x in 0..width(line) {
                    let shown = l.map.to_source(Cell { line: at, col: x });
                    let expected = (x + 1 >= col).then_some(source.start);
                    assert_eq!(shown, expected, "{what}: column {x}");
                }
                at += 1;
            }
            for offset in source.clone() {
                let cell = l.map.to_cell(offset).expect("the formula is shown");
                let rows = at - usize::from(high)..at;
                assert!(rows.contains(&cell.line), "{what}: {offset} is at {cell:?}");
            }
        }
        assert_eq!(rows.next(), None, "{what}: more text");
        // The rest of the document, blank rows too.
        let rest = |l: &Layout| -> Vec<Line> {
            let lines = l.lines.iter().filter(|line| !own(line));
            lines.cloned().collect()
        };
        assert_eq!(rest(&l), rest(&lay(&d, 40, &joining(join_lines))), "{what}");
        let last = l.lines.iter().rposition(|line| own(&line)).unwrap();
        assert_eq!(last + 1, at, "{what}: rows more");
        // No offset of the text is in a room.
        for (n, line) in l.lines.iter().enumerate() {
            for unit in l.map.units(n) {
                let in_formula = formulas.iter().any(|(_, s)| s.contains(&unit.offset));
                assert_eq!(in_formula, line.picture.is_some(), "{what}: {unit:?}");
            }
        }
    }
}

#[test]
fn the_text_ends_above_the_room_and_goes_on_under_it() {
    for pieces in PARAGRAPHS {
        let md = paragraph(pieces);
        assert_pieces(&md, pieces, ("", ""), &format!("{md:?}"));
        let md = format!("before\n\n{md}\nafter\n");
        assert_pieces(&md, pieces, ("", ""), &format!("{md:?}"));
    }
}

/// As the first thing of an item, beside its marker or box, and later; in a
/// quote, whose bar is on each row, an alert and a footnote; in a quote in a
/// list and a list in a quote.
#[test]
fn in_a_container_every_row_has_the_prefix_of_a_paragraph_there() {
    for context in CONTEXTS {
        for pieces in PARAGRAPHS {
            let md = inside(context, &paragraph(pieces)).unwrap();
            assert_pieces(&md, pieces, context.shown, &format!("{md:?}"));
        }
    }
}

#[test]
fn a_file_with_crlf_has_the_same_rows() {
    for context in CONTEXTS {
        for pieces in PARAGRAPHS {
            let md = inside(context, &paragraph(pieces)).unwrap();
            let crlf = md.replace('\n', "\r\n");
            assert_pieces(&crlf, pieces, context.shown, &format!("{crlf:?}"));
            let options = |d: &Document| with(d, &[0, 1, 2], joining(true));
            let (d, other) = (doc(&md), doc(&crlf));
            let rows = texts(&lay(&d, 40, &options(&d)));
            assert_eq!(texts(&lay(&other, 40, &options(&other))), rows, "{crlf:?}");
        }
    }
}

/// Lines of a paragraph in a container need not have its marks.
#[test]
fn a_formula_on_a_lazy_line_has_its_room_in_the_container() {
    let one = [Text("above"), Formula("$$x$$"), Text("below")];
    let bars = ("│ ", "│ ");
    for (md, shown) in [
        ("> above\n$$x$$\nbelow\n", bars),
        ("> above\n$$x$$\n> below\n", bars),
        ("> above\n> $$x$$\nbelow\n", bars),
        ("> above\n$$\nx\n$$\nbelow\n", bars),
        ("> above\n> $$\nx\n> $$\nbelow\n", bars),
        ("- above\n$$x$$\nbelow\n", ("• ", "  ")),
        ("- > above\n$$x$$\n  > below\n", ("• │ ", "  │ ")),
    ] {
        assert_pieces(md, &one, shown, &format!("{md:?}"));
    }
}

/// Blanks round it, more than a paragraph's first line may have, and a hard
/// break at the end of a line: neither gives a row.
#[test]
fn blanks_and_hard_breaks_beside_it_give_no_row() {
    let one = [Text("above"), Formula("$$x$$"), Text("below")];
    for md in [
        "above  \n$$x$$\nbelow\n",
        "above\\\n$$x$$\nbelow\n",
        "above\n$$x$$  \nbelow\n",
        "above  \n$$x$$    \nbelow\n",
        "above \n  $$x$$ \n  below\n",
        "above\n          $$x$$\t\nbelow\n",
        "above\n\t$$x$$ \t \nbelow\n",
    ] {
        for md in [md.to_owned(), md.replace('\n', "\r\n")] {
            assert_pieces(&md, &one, ("", ""), &format!("{md:?}"));
        }
    }
    for md in ["$$x$$  \nbelow\n", "   $$x$$ \nbelow\n"] {
        assert_pieces(md, &one[1..], ("", ""), &format!("{md:?}"));
    }
    for md in ["above  \n$$x$$", "above\n$$x$$   ", "above\n$$x$$ \n\n"] {
        assert_pieces(md, &one[..2], ("", ""), &format!("{md:?}"));
    }
}

/// The texts of `md` in twenty columns, with pictures for the formulas `which`.
fn rows(md: &str, which: &[usize], join_lines: bool) -> Vec<String> {
    let d = doc(md);
    texts(&lay(&d, 20, &with(&d, which, joining(join_lines))))
}

/// The lines above are joined and wrapped by themselves, and so are those
/// below: no word goes from one side to the other.
#[test]
fn the_lines_above_are_joined_and_those_below_and_none_across_it() {
    let room = " ".repeat(12);
    let md = "one two\nthree four five six\n$$x$$\nseven\neight nine ten eleven\n";
    let joined = [
        "one two three four",
        "five six",
        &room,
        &room,
        &room,
        "seven eight nine ten",
        "eleven",
    ];
    assert_eq!(rows(md, &[0], true), joined);
    let kept = [
        "one two",
        "three four five six",
        &room,
        &room,
        &room,
        "seven",
        "eight nine ten",
        "eleven",
    ];
    assert_eq!(rows(md, &[0], false), kept);
    let quoted: String = md.lines().map(|line| format!("  > {line}\n")).collect();
    let shown = rows(&quoted.replacen(' ', "-", 1), &[0], true);
    let expected = [
        "• │ one two three",
        "  │ four five six",
        &format!("  │ {room}"),
        &format!("  │ {room}"),
        &format!("  │ {room}"),
        "  │ seven eight nine",
        "  │ ten eleven",
    ];
    assert_eq!(shown, expected);
}

/// It is a part of the text round it, as without pictures, and the room of
/// the other is where it was.
#[test]
fn a_formula_without_a_picture_is_text_beside_one_with_a_room() {
    let room = " ".repeat(12);
    let small = " ".repeat(6);
    let md = "a\n$$x$$\nb\n$$y$$\nc\n";
    let first = ["a", &room, &room, &room, "b $$y$$ c"];
    assert_eq!(rows(md, &[0], true), first);
    assert_eq!(rows(md, &[1], true), ["a $$x$$ b", &small, "c"]);
    assert_eq!(rows(md, &[1], false), ["a", "$$x$$", "b", &small, "c"]);
    let beside = "$$x$$\n$$y$$\n";
    assert_eq!(rows(beside, &[1], true), ["$$x$$", &small]);
    let last = [&room, &room, &room, "$$y$$"];
    assert_eq!(rows(beside, &[0], true), last);
}

/// What keeps its source beside one that is drawn: a formula with a full stop
/// after it, and one within the text, whose pictures are higher than a line.
#[test]
fn a_formula_beside_text_on_its_line_stays_in_the_text_round_a_room() {
    let small = " ".repeat(6);
    let md = "a\n$$x$$.\n$$y$$\nso $$z$$\nb\n";
    let d = doc(md);
    let mut options = LayoutOptions::default();
    for (id, _) in picture_common::spans(&d) {
        options.drawings.insert(id, sized(4, 2));
    }
    for (id, _) in standing(&d) {
        options.drawings.insert(id, sized(4, 1));
    }
    assert_eq!(options.drawings.len(), 3, "the premise");
    assert_eq!(
        texts(&lay(&d, 40, &options)),
        ["a $$x$$.", &small, "so $$z$$ b"]
    );
}

/// Lines of words, with a hard break at the end of some, or with markup.
fn chunk() -> impl Strategy<Value = String> {
    let word = prop::sample::select(vec![
        "a",
        "words",
        "*em*",
        "`code`",
        "$y$",
        "[link](u)",
        "日本語",
        "longer-than-it-is",
    ]);
    let line = prop::collection::vec(word, 1..6).prop_map(|words| words.join(" "));
    let ends = prop::sample::select(vec!["\n", "\n", "  \n", "\\\n"]);
    prop::collection::vec((line, ends), 1..4).prop_map(|lines| {
        let mut text: String = lines.iter().flat_map(|(l, e)| [l.as_str(), e]).collect();
        // A break at the end of a paragraph is none.
        text.truncate(text.trim_end_matches(['\n', ' ', '\\']).len());
        text + "\n"
    })
}

/// A formula with the lines round it that are its own.
fn formula() -> impl Strategy<Value = String> {
    let written = vec!["$$x$$", "$$\nx\n$$", "$$x\n+y$$", "  $$x$$  ", "$$x$$\t"];
    prop::sample::select(written).prop_map(|formula| format!("{formula}\n"))
}

/// The runs of a row, the column, the width and the offset of its units, and
/// the column and the width of the pictures within it.
type Row = (Runs, Vec<(usize, usize, usize)>, Vec<(usize, usize)>);

/// `options` with a picture one row high, of `cols` columns, for each formula
/// of `d` that is within a line.
fn with_words(d: &Document, cols: u16, mut options: LayoutOptions) -> LayoutOptions {
    for (id, _) in within_lines(d) {
        options.drawings.insert(id, sized(cols, 1));
    }
    options
}

fn inline(line: &Line) -> Vec<(usize, usize)> {
    let pictures = line.inline.iter();
    pictures
        .map(|picture| (picture.col, picture.width))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// A paragraph is its texts, each laid out as if it were alone, with the
    /// rooms between them. The formulas within a text have pictures too, each
    /// a word of it where it fits.
    #[test]
    fn a_paragraph_is_the_rows_of_its_texts_and_the_rooms(
        parts in prop::collection::vec(
            (prop::option::of(chunk()), formula(), (1u16..60, 1u16..6)),
            1..4,
        ),
        end in prop::option::of(chunk()),
        width in 1usize..60,
        join_lines in any::<bool>(),
        cols in 1u16..12,
    ) {
        prop_assume!(parts.len() > 1 || end.is_some() || parts[0].0.is_some());
        let mut md = String::new();
        let mut expected: Vec<Row> = Vec::new();
        let add = |md: &mut String, chunk: &Option<String>, expected: &mut Vec<Row>| {
            let Some(chunk) = chunk else { return };
            let d = doc(chunk);
            let l = lay(&d, width, &with_words(&d, cols, joining(join_lines)));
            for (n, line) in l.lines.iter().enumerate() {
                let units = l.map.units(n);
                let units = units.map(|u| (u.col, u.width, u.offset + md.len())).collect();
                expected.push((line.runs.clone(), units, inline(line)));
            }
            md.push_str(chunk);
        };
        let mut sizes = Vec::new();
        for (above, formula, (cols, rows)) in &parts {
            add(&mut md, above, &mut expected);
            let at = md.len() + formula.find('$').unwrap();
            md.push_str(formula);
            sizes.push((*cols, *rows));
            let cells = usize::from(*cols) + 2;
            expected.extend((0..*rows).map(|_| (Runs::default(), vec![(0, cells, at)], Vec::new())));
        }
        add(&mut md, &end, &mut expected);

        let d = doc(&md);
        let ids = standing(&d);
        prop_assert_eq!(ids.len(), parts.len(), "the premise: {:?}", md);
        let words = within_lines(&d).len();
        let mut options = with_words(&d, cols, joining(join_lines));
        for ((id, _), (cols, rows)) in ids.into_iter().zip(sizes) {
            options.drawings.insert(id, sized(cols, rows));
        }
        let l = lay(&d, width, &options);
        prop_assert_eq!(l.lines.len(), expected.len(), "{:?}: {:#?}", md, texts(&l));
        let drawn: usize = l.lines.iter().map(|line| line.inline.len()).sum();
        let fits = usize::from(cols) <= width;
        prop_assert_eq!(drawn, if fits { words } else { 0 }, "{:?}: {:#?}", md, texts(&l));
        for (n, (line, (runs, units, pictures))) in l.lines.iter().zip(expected).enumerate() {
            let got: Vec<_> = l.map.units(n).map(|u| (u.col, u.width, u.offset)).collect();
            prop_assert_eq!(got, units, "{:?}: row {}", md, n);
            prop_assert_eq!(inline(line), pictures, "{:?}: row {}", md, n);
            if line.picture.is_none() {
                // The ids of links are counted through the document.
                let shown = |runs: &Runs| -> Vec<_> {
                    let one = |r: &Run| (r.text.clone(), r.class.clone(), r.link.is_some());
                    runs.iter().map(one).collect()
                };
                prop_assert_eq!(shown(&line.runs), shown(&runs), "{:?}: row {}", md, n);
            } else {
                prop_assert!(runs.is_empty(), "{:?}: row {}", md, n);
            }
        }
    }
}
