//! Mermaid diagrams, drawn by `vt-mermaid`: the only module that names it.

use std::borrow::Cow;

use pathlamp_text::{WidthOptions, width_of};
use vt_mermaid::{Canvas, Error, GlyphSet, MAX_NODES, MAX_WIDTH, Paint, Settings, Styles};

use crate::stand_in::StandIns;
use crate::{Glyphs, NotDrawn, Role, Run, TextDrawing};

/// How many of the library's own answers to which width a diagram needs
/// are tried before the widest drawing is.
const GUESSES: usize = 2;

/// A diagram the library can be asked to draw at one width after another.
pub(crate) struct Diagram {
    source: String,
    stand_ins: StandIns,
    glyphs: GlyphSet,
}

impl Diagram {
    pub(crate) fn new(source: &str, glyphs: Glyphs) -> Self {
        let (source, stand_ins) = StandIns::hide(source);
        let glyphs = match glyphs {
            Glyphs::Unicode => GlyphSet::Unicode,
            Glyphs::Ascii => GlyphSet::Ascii,
        };
        Self {
            source,
            stand_ins,
            glyphs,
        }
    }

    /// The diagram no wider than `width`, or a width it does fit.
    pub(crate) fn fitted(&self, width: usize) -> Result<TextDrawing, NotDrawn> {
        if has_too_many_groups(&self.source) {
            return Err(NotDrawn::TooLarge);
        }
        self.drawn(width).map_err(|why| match why {
            NotDrawn::TooNarrow { needs } => self.needed(width, needs),
            why => why,
        })
    }

    /// Why the diagram is not drawn at `width`, where the library says it
    /// needs `guess`.
    ///
    /// The library lays a diagram out for the width it gets, so at the
    /// width it named it can come to another layout that is wider still.
    /// So the answer is a width the diagram was drawn at. That takes at
    /// most [`GUESSES`] + 2 drawings, mostly one or two.
    fn needed(&self, width: usize, mut guess: usize) -> NotDrawn {
        let widest = usize::from(MAX_WIDTH);
        for _ in 0..GUESSES {
            if guess <= width || guess >= widest {
                break;
            }
            match self.drawn(guess) {
                Ok(drawing) => return self.fits_in(guess, drawing.width, width),
                Err(NotDrawn::TooNarrow { needs }) if needs > guess => guess = needs,
                Err(_) => break,
            }
        }
        if width >= widest {
            return NotDrawn::TooLarge;
        }
        match self.drawn(widest) {
            Ok(drawing) => self.fits_in(widest, drawing.width, width),
            Err(NotDrawn::TooNarrow { .. }) => NotDrawn::TooLarge,
            Err(why) => why,
        }
    }

    /// That `width` is too narrow for the diagram, which was drawn at
    /// `drawn_at` and took `took` cells of it: those are enough if it is
    /// drawn at them too.
    fn fits_in(&self, drawn_at: usize, took: usize, width: usize) -> NotDrawn {
        let enough = width < took && took < drawn_at && self.drawn(took).is_ok();
        NotDrawn::TooNarrow {
            needs: if enough { took } else { drawn_at },
        }
    }

    /// The library's drawing at `width`. The width in a `TooNarrow` is
    /// what the library says, and is not tried.
    fn drawn(&self, width: usize) -> Result<TextDrawing, NotDrawn> {
        let max_width = u16::try_from(width).unwrap_or(MAX_WIDTH);
        // A colour the source asks for has no place in a run.
        let settings = Settings::new(max_width).styles(Styles::Ignored);
        let canvas = vt_mermaid::render_with(&self.source, settings).map_err(|e| reason(&e))?;
        let rows = self.rows(&canvas);
        if rows.iter().flatten().all(|run| run.role == Role::Blank) {
            return Err(NotDrawn::Invalid);
        }
        let drawing = TextDrawing {
            width: rows.iter().map(|row| row_width(row)).max().unwrap_or(0),
            rows,
        };
        // Characters that join across two labels, or one the library
        // counts otherwise.
        if drawing.width > width {
            return Err(NotDrawn::TooNarrow {
                needs: drawing.width,
            });
        }
        Ok(drawing)
    }

    fn rows(&self, canvas: &Canvas<Paint>) -> Vec<Vec<Run>> {
        let row = |runs: Vec<vt_mermaid::Run<Paint>>| {
            let mut row: Vec<Run> = Vec::new();
            for run in runs {
                let role = role(run.role.role, &run.text);
                // Only what the library draws itself: the titles of a
                // group, as the labels, are the author's.
                let drawn = match role {
                    Role::Node | Role::Edge if run.text.chars().any(|c| larger(c) != c) => {
                        Cow::Owned(run.text.chars().map(larger).collect())
                    }
                    _ => Cow::Borrowed(run.text.as_str()),
                };
                let text = self.stand_ins.show(&drawn);
                match row.last_mut() {
                    Some(last) if last.role == role => last.text.push_str(&text),
                    _ => row.push(Run { text, role }),
                }
            }
            row
        };
        canvas.rows(self.glyphs).map(row).collect()
    }
}

/// The mark drawn in place of `c`, one of the library's.
///
/// The library takes small arrows, triangles and diamonds, which look like
/// dots, to keep clear of characters of ambiguous width. A terminal that
/// draws those two cells wide gets an ASCII drawing already, so the larger
/// ones can be used here.
fn larger(c: char) -> char {
    match c {
        '▴' => '▲',
        '▸' => '▶',
        '▾' => '▼',
        '◂' => '◀',
        '▵' => '△',
        '▹' => '▷',
        '▿' => '▽',
        '◃' => '◁',
        '⬥' => '◆',
        '⬦' => '◇',
        c => c,
    }
}

fn row_width(row: &[Run]) -> usize {
    let text: String = row.iter().map(|run| run.text.as_str()).collect();
    width_of(&text, WidthOptions::default())
}

fn role(role: vt_mermaid::Role, text: &str) -> Role {
    use vt_mermaid::Role as Drawn;
    match role {
        Drawn::Plain if text.chars().all(|c| c == ' ') => Role::Blank,
        Drawn::Node | Drawn::Done | Drawn::Active | Drawn::Critical => Role::Node,
        Drawn::Edge => Role::Edge,
        Drawn::Group => Role::Group,
        // The library may get more roles; to a reader they are text.
        Drawn::Plain | Drawn::Label | Drawn::Code | _ => Role::Label,
    }
}

/// The library's error as ours. Its text quotes the source, so none of it
/// is kept.
fn reason(error: &Error) -> NotDrawn {
    match error {
        Error::TooWide { width, .. } => NotDrawn::TooNarrow { needs: *width },
        Error::Unsupported { .. } => NotDrawn::Unsupported,
        Error::Invalid { .. } => NotDrawn::Invalid,
        // It found no way for a line past the nodes.
        Error::Unroutable { .. } => NotDrawn::TooLarge,
        error if error.is_limit() => NotDrawn::TooLarge,
        // The library may get more errors, so the compiler asks for this
        // arm; none of 0.6.1 comes here.
        _ => NotDrawn::Invalid,
    }
}

/// Whether `source` opens more groups than a drawing may hold.
///
/// The library goes a call deeper for each group inside another, and in an
/// ER diagram it counts them only as they close: some thousand of them,
/// far under the limit on the source, use up the stack of a thread, which
/// ends the program.
fn has_too_many_groups(source: &str) -> bool {
    let word = "subgraph".as_bytes();
    let opened = source
        .as_bytes()
        .windows(word.len())
        .filter(|w| w.eq_ignore_ascii_case(word));
    opened.count() > MAX_NODES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_past_the_limit_of_a_drawing_are_too_many() {
        let nested = |word: &str, count: usize| {
            format!("erDiagram\n{}", format!("{word} a\n").repeat(count))
        };
        for word in ["subgraph", "SubGraph"] {
            assert!(!has_too_many_groups(&nested(word, MAX_NODES)), "{word}");
            assert!(has_too_many_groups(&nested(word, MAX_NODES + 1)), "{word}");
        }
    }

    /// On the stack a thread has by default. An overflow would end the
    /// test program.
    #[test]
    fn groups_nested_as_deep_as_a_source_can_are_too_large() {
        let open = "subgraph a\n";
        let source = format!(
            "erDiagram\n{}",
            open.repeat(crate::MAX_SOURCE / open.len() - 1)
        );
        let answer = std::thread::spawn(move || crate::mermaid_text(&source, 80, Glyphs::Unicode));
        assert_eq!(answer.join().unwrap(), Err(NotDrawn::TooLarge));
    }
}
