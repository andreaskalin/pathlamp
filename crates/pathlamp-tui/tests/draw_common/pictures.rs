//! The pictures of formulas (markdown 6, room-for-pictures), which the tests
//! give in the place of whoever draws them: the session their sizes, the view
//! the pictures themselves. And the readers for where they are on the screen.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use pathlamp_core::{Document, Session};
use pathlamp_layout::{DrawnId, PictureSize};
use pathlamp_model::{Block, BlockKind, Span, SpanKind};
use pathlamp_term::pictures::Picture;
use pathlamp_term::{Caps, CellSize, Images, UnderlineStyle};
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use ratatui::buffer::Cell;
use ratatui::style::Modifier;

/// A cell of a terminal with pictures.
const CELL: CellSize = CellSize {
    width: 10,
    height: 20,
};

/// `caps` of a terminal that shows pictures as well, and underlines.
pub fn of_pictures(caps: Caps) -> Caps {
    Caps {
        images: Images::Kitty,
        cell_size: Some(CELL),
        underline: UnderlineStyle::Single,
        ..caps
    }
}

/// The picture of a formula.
struct Given {
    size: PictureSize,
    /// `None` while there is only the size: its room is empty.
    picture: Option<Picture>,
}

/// The formulas that have a picture, by their TeX with one blank for any
/// white space in it; one within a line of text is in dollar signs, `$x$`, so
/// that the same TeX in a block has another. What is given later is there from
/// the next turn on when the session is told the sizes again
/// ([`Pictures::size`]): it asks for them when it is given a function, and not
/// at every turn.
#[derive(Clone, Default)]
pub struct Pictures(Arc<Mutex<BTreeMap<String, Given>>>);

/// `tex` as [`Pictures`] knows it.
fn named(tex: &str) -> String {
    tex.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The formula `tex` within a line of text as [`Pictures`] knows it.
pub fn in_line(tex: &str) -> String {
    format!("${}$", named(tex))
}

impl Pictures {
    /// Each TeX with the columns and the rows of its picture.
    pub fn of<'a>(of: impl IntoIterator<Item = (&'a str, (u16, u16))>) -> Pictures {
        let pictures = Pictures::default();
        for (tex, size) in of {
            pictures.put(tex, size);
        }
        pictures
    }

    /// Gives `tex` another picture, of `cols` by `rows` cells.
    pub fn put(&self, tex: &str, (cols, rows): (u16, u16)) {
        self.put_size(tex, (cols, rows));
        let size = |cells: u16, pixels: u16| u32::from(cells) * u32::from(pixels);
        // No terminal reads it.
        let png = tex.as_bytes().to_vec();
        let picture = Picture::new(png, size(cols, CELL.width), size(rows, CELL.height));
        let mut given = self.0.lock().unwrap();
        given.get_mut(&named(tex)).unwrap().picture = Some(picture);
    }

    /// Gives `tex` the size of a picture that is not there.
    pub fn put_size(&self, tex: &str, (cols, rows): (u16, u16)) {
        let given = Given {
            size: PictureSize { cols, rows },
            picture: None,
        };
        self.0.lock().unwrap().insert(named(tex), given);
    }

    /// Has `session` know the sizes.
    pub fn size(&self, session: &mut Session) {
        let pictures = self.clone();
        session.set_pictures(move |tex| {
            let given = pictures.0.lock().unwrap();
            given.get(&named(tex)).map(|given| given.size)
        });
        let pictures = self.clone();
        session.set_pictures_in_lines(move |tex| {
            let given = pictures.0.lock().unwrap();
            given.get(&in_line(tex)).map(|given| given.size)
        });
    }

    /// Has `view` show the pictures.
    pub fn show(&self, view: &mut EventLoop) {
        let pictures = self.clone();
        view.view_mut().set_pictures(move |document, id| {
            let name = name_of(document, id)?;
            let given = pictures.0.lock().unwrap();
            given.get(&name)?.picture.clone()
        });
    }
}

/// What [`Pictures`] has the picture by that `id` of `document` is of: a
/// formula that is a block, or the `math` span that begins at its place, in
/// other markup and the cell of a table too.
fn name_of(document: &Document, id: &DrawnId) -> Option<String> {
    fn find<'a>(blocks: &'a [Block], id: &str) -> Option<&'a Block> {
        let mut blocks = blocks.iter();
        blocks.find_map(|block| {
            if block.id == id {
                Some(block)
            } else {
                find(&block.children, id)
            }
        })
    }
    let block = find(&document.blocks, &id.block)?;
    match (&block.kind, id.span) {
        (BlockKind::Math { tex, .. }, None) => Some(named(tex)),
        (_, Some(place)) => {
            let at = block.source.start.offset + place;
            let cells = block.rows.iter().flatten();
            let mut spans = [&block.spans].into_iter().chain(cells);
            let tex = spans.find_map(|spans| formula_at(spans, at))?;
            let alone = block.kind == BlockKind::Paragraph
                && is_on_lines_of_its_own(document.text.text(), &block.spans, at);
            Some(if alone { named(tex) } else { in_line(tex) })
        }
        _ => None,
    }
}

/// The TeX of the `math` span among `spans`, at any depth, that begins at `at`.
fn formula_at(spans: &[Span], at: usize) -> Option<&str> {
    spans.iter().find_map(|span| match &span.tex {
        Some(tex) => (span.source.start.offset == at).then_some(tex.as_str()),
        None => formula_at(&span.children, at),
    })
}

/// Whether the formula at `at` is one of the paragraph's own `spans`, in `$$`,
/// with nothing but blanks beside it on its lines of `text`.
fn is_on_lines_of_its_own(text: &str, spans: &[Span], at: usize) -> bool {
    let Some(nth) = spans.iter().position(|s| s.source.start.offset == at) else {
        return false;
    };
    let is_blank =
        |s: &&Span| s.kind == SpanKind::Text && s.text.trim_matches([' ', '\t']).is_empty();
    let before = spans[..nth].iter().rev().find(|span| !is_blank(span));
    let line = text[spans[nth].source.end.offset..].split('\n').next();
    spans[nth].kind == SpanKind::Math
        && text[at..].starts_with("$$")
        && before.is_none_or(|span| span.kind == SpanKind::Break)
        && line.is_none_or(|line| line.trim_matches([' ', '\t', '\r']).is_empty())
}

/// A part of a picture on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnScreen {
    pub tex: String,
    /// The column and the row of its first cell, from 0, the breadcrumbs
    /// being row 0.
    pub at: (u16, u16),
    /// The columns and rows of the picture that are left and above of the
    /// part, and those that it has.
    pub part: [u16; 4],
}

/// The parts of pictures on the screen, from the top and the left. Every cell of
/// them is a blank in no style, whatever is selected and wherever the cursor
/// is: the picture keeps its look. Those of one within a line of text may be
/// underlined, all of them or none.
pub fn pictures_on(view: &mut EventLoop) -> Vec<OnScreen> {
    let view = view.view_mut();
    let screen = render_screen(view, view.size().unwrap());
    let mut found: Vec<OnScreen> = Vec::new();
    for placement in screen.pictures() {
        let part = placement.part;
        let tex = std::str::from_utf8(placement.picture.png()).unwrap();
        let first = &screen.buffer[(placement.x, placement.y)];
        let mut look = Cell::default();
        if tex.starts_with('$') && first.modifier.contains(Modifier::UNDERLINED) {
            look.modifier = Modifier::UNDERLINED;
        }
        for y in placement.y..placement.y + part.rows {
            for x in placement.x..placement.x + part.cols {
                let cell = &screen.buffer[(x, y)];
                assert_eq!(*cell, look, "({x}, {y}) under {tex:?}");
            }
        }
        found.push(OnScreen {
            tex: tex.to_owned(),
            at: (placement.x, placement.y),
            part: [part.x, part.y, part.cols, part.rows],
        });
    }
    found.sort_by_key(|picture| (picture.at.1, picture.at.0));
    found
}

/// The picture `n` of those on the screen, from the top.
#[track_caller]
pub fn nth_picture(view: &mut EventLoop, n: usize) -> OnScreen {
    let shown = pictures_on(view);
    let picture = shown.get(n).cloned();
    picture.unwrap_or_else(|| panic!("{} pictures on the screen, not {}", shown.len(), n + 1))
}

/// All of the picture of `tex`, `cols` by `rows` cells, at the cell `at`.
pub fn whole(tex: &str, at: (u16, u16), (cols, rows): (u16, u16)) -> OnScreen {
    OnScreen {
        tex: tex.to_owned(),
        at,
        part: [0, 0, cols, rows],
    }
}
