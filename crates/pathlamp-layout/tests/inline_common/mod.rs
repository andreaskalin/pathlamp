//! Shared by the tests of a picture within a line of text (markdown 6,
//! room-in-a-line). A picture there is one word of as many cells, so a text
//! with pictures is laid out as the same text with as many letters in the
//! place of each formula, its twin, but for what the cells of the formulas
//! show. The files that use this have `common` and `picture_common` too.
#![allow(dead_code)]

use std::ops::Range;

use pathlamp_layout::{
    BlockHeight, Cell, DrawnId, Glyphs, InlinePicture, Layout, LayoutOptions, Line, Run, heights,
    layout, layout_blocks, layout_pieces, line_width, pieces_with_tables,
};
use pathlamp_model::Document;
use pathlamp_text::{graphemes, width_of};

use crate::common::{doc, texts};
use crate::picture_common::{sized, spans, standing};

/// A formula within a line, and the letters of its twin.
#[derive(Debug, Clone)]
pub struct Formula {
    pub id: DrawnId,
    /// Its marks included.
    pub source: Range<usize>,
    /// The columns of its picture; without one its twin is its source.
    pub cols: Option<usize>,
    letters: Range<usize>,
}

/// A text with formulas within its lines, some with pictures, and its twin.
pub struct Case {
    pub document: Document,
    twin: Document,
    pub formulas: Vec<Formula>,
}

/// A cell of a row: the first of a character has it all.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    text: String,
    /// `None` where a formula is, whose class is the layout's to say.
    class: Option<String>,
    link: Option<String>,
}

/// The formulas of `document` that are not on lines of their own in a
/// paragraph, in order.
pub fn within_lines(document: &Document) -> Vec<(DrawnId, Range<usize>)> {
    let alone = standing(document);
    let mut found = spans(document);
    found.retain(|one| !alone.contains(one));
    found.sort_by_key(|(_, source)| source.start);
    found
}

/// What each of the cells of `runs` shows, the characters of each run on their
/// own.
fn cells(runs: &[Run], options: &LayoutOptions) -> Vec<Shown> {
    let mut cells = Vec::new();
    for run in runs {
        for text in graphemes(&run.text) {
            for n in 0..width_of(text, options.width) {
                cells.push(Shown {
                    text: if n == 0 {
                        text.to_owned()
                    } else {
                        String::new()
                    },
                    class: Some(run.class.clone()),
                    link: run.link.clone(),
                });
            }
        }
    }
    cells
}

impl Case {
    /// The text `md`, whose formulas within a line have pictures of `cols`
    /// columns, one for each of them.
    #[track_caller]
    pub fn new(md: &str, cols: &[Option<usize>]) -> Case {
        let document = doc(md);
        let found = within_lines(&document);
        assert_eq!(found.len(), cols.len(), "{md:?}: the premise: {found:?}");
        let (mut text, mut at) = (String::new(), 0);
        let mut formulas = Vec::new();
        for ((id, source), cols) in found.into_iter().zip(cols) {
            text.push_str(&md[at..source.start]);
            at = source.end;
            let start = text.len();
            match cols {
                Some(cols) => text.push_str(&"m".repeat(*cols)),
                None => text.push_str(&md[source.clone()]),
            }
            formulas.push(Formula {
                id,
                source,
                cols: *cols,
                letters: start..text.len(),
            });
        }
        text.push_str(&md[at..]);
        Case {
            document,
            twin: doc(&text),
            formulas,
        }
    }

    /// The same with a picture for each formula.
    #[track_caller]
    pub fn all(md: &str, cols: &[usize]) -> Case {
        let cols: Vec<_> = cols.iter().copied().map(Some).collect();
        Case::new(md, &cols)
    }

    /// `options` with the pictures.
    pub fn with(&self, options: &LayoutOptions) -> LayoutOptions {
        let mut options = options.clone();
        for formula in &self.formulas {
            if let Some(cols) = formula.cols {
                let picture = sized(cols.try_into().unwrap(), 1);
                options.drawings.insert(formula.id.clone(), picture);
            }
        }
        options
    }

    pub fn layout(&self, width: usize, options: &LayoutOptions) -> Layout {
        layout(&self.document, width, &self.with(options), Glyphs::Unicode)
    }

    /// The formula with a picture that has the letter at `offset` of the twin.
    fn at_letter(&self, offset: usize) -> Option<usize> {
        let mut formulas = self.formulas.iter();
        formulas.position(|f| f.cols.is_some() && f.letters.contains(&offset))
    }

    /// The offset of the text for one of the twin that is in no picture's
    /// letters, but maybe at their start or end.
    fn back(&self, offset: usize) -> usize {
        let before = self.formulas.iter();
        match before.rev().find(|f| f.letters.start <= offset) {
            Some(f) if offset == f.letters.start => f.source.start,
            Some(f) if offset >= f.letters.end => f.source.end + (offset - f.letters.end),
            Some(f) if f.cols.is_none() => f.source.start + (offset - f.letters.start),
            Some(f) => panic!("{offset} is among the letters of {f:?}"),
            None => offset,
        }
    }

    /// Whether the formulas without a picture are formulas in the twin too: one
    /// right before a letter is none.
    pub fn has_like_formulas(&self) -> bool {
        let without = self.formulas.iter().filter(|f| f.cols.is_none());
        within_lines(&self.twin).len() == without.count()
    }

    /// Whether the twin has a formula's letters on two rows: a word wider than
    /// a line, which a picture is not broken as.
    pub fn is_broken(&self, width: usize, options: &LayoutOptions) -> bool {
        let twin = layout(&self.twin, width, options, Glyphs::Unicode);
        self.formulas.iter().filter(|f| f.cols.is_some()).any(|f| {
            let row = |offset| twin.map.to_cell(offset).unwrap().line;
            row(f.letters.start) != row(f.letters.end - 1)
        })
    }

    /// The layout at `width`, checked against that of the twin: rows, cells,
    /// links, sources, places and pictures.
    pub fn compare(&self, width: usize, options: &LayoutOptions) -> Result<Layout, String> {
        let twin = layout(&self.twin, width, options, Glyphs::Unicode);
        let got = self.layout(width, options);
        let differ = |what: String| {
            let md = self.document.text.text();
            let (rows, want) = (texts(&got), texts(&twin));
            format!("{what}\n{md:?} at {width}\nis   {rows:#?}\ntwin {want:#?}")
        };
        if got.lines.len() != twin.lines.len() {
            return Err(differ("other rows".into()));
        }
        if got.tables != twin.tables {
            let (is, want) = (&got.tables, &twin.tables);
            return Err(differ(format!("other tables: {is:?}, not {want:?}")));
        }
        for (n, (line, like)) in got.lines.iter().zip(&twin.lines).enumerate() {
            let mut want = cells(&like.runs, options);
            let mut places: Vec<(usize, usize, usize)> = Vec::new();
            let mut inline: Vec<InlinePicture> = Vec::new();
            for unit in twin.map.units(n) {
                let Some(nth) = self.at_letter(unit.offset) else {
                    places.push((unit.col, unit.width, self.back(unit.offset)));
                    continue;
                };
                want[unit.col].text = " ".into();
                want[unit.col].class = None;
                let formula = &self.formulas[nth];
                if unit.offset == formula.letters.start {
                    let cols = formula.cols.unwrap();
                    places.push((unit.col, cols, formula.source.start));
                    inline.push(InlinePicture {
                        of: formula.id.clone(),
                        col: unit.col,
                        width: cols,
                    });
                }
            }
            let mut shown = cells(&line.runs, options);
            for (cell, want) in shown.iter_mut().zip(&want) {
                if want.class.is_none() {
                    cell.class = None;
                }
            }
            if shown != want {
                return Err(differ(format!("row {n} shows other cells: {shown:?}")));
            }
            let units = got.map.units(n);
            let units: Vec<_> = units.map(|u| (u.col, u.width, u.offset)).collect();
            if units != places {
                return Err(differ(format!("row {n}: {units:?}, not {places:?}")));
            }
            if *line.inline != *inline {
                let is = &line.inline;
                return Err(differ(format!("row {n}: {is:?}, not {inline:?}")));
            }
            let of = |line: &Line| (line.block.clone(), line.row, line.picture.is_some());
            if of(line) != of(like) {
                return Err(differ(format!("row {n} is of another block")));
            }
            let is = line.source.start.offset..line.source.end.offset;
            let source = &like.source;
            let want = self.back(source.start.offset)..self.back(source.end.offset);
            if is != want {
                return Err(differ(format!("row {n} is of {is:?}, not {want:?}")));
            }
        }
        self.compare_places(&got, &twin).map_err(differ)?;
        Ok(got)
    }

    /// Every byte of the text is at the cell its like in the twin is at, those
    /// of a formula at the first cell of its picture.
    fn compare_places(&self, got: &Layout, twin: &Layout) -> Result<(), String> {
        let first_cell = |cell: Cell| -> Cell {
            let mut units = twin.map.units(cell.line);
            let unit = units.find(|u| (u.col..u.col + u.width).contains(&cell.col));
            let start = unit.and_then(|unit| {
                let formula = &self.formulas[self.at_letter(unit.offset)?];
                twin.map.to_cell(formula.letters.start)
            });
            start.unwrap_or(cell)
        };
        for at in 0..self.twin.text.text().len() {
            let nth = self.at_letter(at);
            let start = nth.map(|nth| self.formulas[nth].letters.start);
            if start.is_some_and(|start| start != at) {
                continue;
            }
            let want = twin.map.to_cell(at).map(first_cell);
            let bytes = match nth {
                Some(nth) => self.formulas[nth].source.clone(),
                None => self.back(at)..self.back(at) + 1,
            };
            for at in bytes {
                let is = got.map.to_cell(at);
                if is != want {
                    return Err(format!("the byte {at} is at {is:?}, not {want:?}"));
                }
            }
        }
        for (line, row) in got.lines.iter().enumerate() {
            for picture in &row.inline {
                let formula = self.formulas.iter().find(|f| f.id == picture.of);
                let start = formula.map(|f| f.source.start);
                for col in picture.col..picture.col + picture.width {
                    let is = got.map.to_source(Cell { line, col });
                    if is != start {
                        return Err(format!("{col} of row {line} is of {is:?}"));
                    }
                }
            }
        }
        Ok(())
    }

    /// Checks the layout at `width` against that of the twin, and what is
    /// counted and laid out in parts against it.
    #[track_caller]
    pub fn assert_is_as_letters(&self, width: usize, options: &LayoutOptions) -> Layout {
        let md = self.document.text.text();
        assert!(!self.is_broken(width, options), "{md:?}: the premise");
        let got = self.compare(width, options);
        let got = got.unwrap_or_else(|why| panic!("{why}"));
        self.assert_parts(&got, width, options);
        got
    }

    /// Checks that the heights and each piece laid out alone are of the lines
    /// that `whole`, the layout at `width`, has.
    #[track_caller]
    pub fn assert_parts(&self, whole: &Layout, width: usize, options: &LayoutOptions) {
        let (options, glyphs) = (self.with(options), Glyphs::Unicode);
        let what = format!("{:?} at {width}", self.document.text.text());
        let of = |block: &BlockHeight| (block.height, block.first_text, block.widest);
        let counted = heights(&self.document, width, &options, glyphs);
        let counted: Vec<_> = counted.blocks.iter().map(of).collect();
        let blocks = self.document.blocks.iter().map(|block| {
            let of_it = |line: &&Line| line.block.split('.').next() == Some(&block.id);
            let lines: Vec<&Line> = whole.lines.iter().filter(of_it).collect();
            let text = |line: &&Line| line.runs.iter().any(|run| !run.text.is_empty());
            let widest = lines.iter().map(|line| line_width(line, &options)).max();
            (
                lines.len(),
                lines.iter().position(text),
                widest.unwrap_or(0),
            )
        });
        assert_eq!(counted, blocks.collect::<Vec<_>>(), "the heights of {what}");
        let pieces = pieces_with_tables(&self.document, width, &options, glyphs);
        let mut lines = Vec::new();
        for n in 0..pieces.len() {
            let range = n..n + 1;
            let part = layout_pieces(
                &self.document,
                &pieces,
                width,
                &options,
                glyphs,
                range,
                None,
            );
            for (i, line) in part.lines.into_iter().enumerate() {
                let units: Vec<_> = part.map.units(i).collect();
                lines.push((line, units));
            }
        }
        let all = whole.lines.iter().cloned().enumerate();
        let all: Vec<_> = all
            .map(|(i, line)| (line, whole.map.units(i).collect()))
            .collect();
        assert!(lines == all, "the pieces of {what}: {lines:#?}");
        let kept = layout_blocks(&self.document, width, &options, glyphs, Some(whole), &[]);
        assert!(kept == *whole, "{what}: kept from the layout before");
    }
}
