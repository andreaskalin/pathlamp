//! Drawings: the source of a mermaid diagram into rows of text.
//!
//! This is a pure crate that performs no I/O. It knows nothing of the
//! document model or of colours: a row is a list of [`Run`]s, and a run
//! says what it is part of, so the client picks its style. It is the only
//! crate that names a drawing library, and no type of that library is
//! part of what it offers, so the library can be replaced.

mod mermaid;
mod stand_in;

/// The longest source that is read, in bytes. A longer one is
/// [`NotDrawn::TooLarge`] before the drawing library sees it.
pub const MAX_SOURCE: usize = 64 * 1024;

/// The characters a diagram is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyphs {
    /// Box drawing characters.
    Unicode,
    /// ASCII only. A label keeps its own characters.
    Ascii,
}

/// What a run is part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// The outline of a node, or the bar of a task.
    Node,
    /// A line between nodes, a message or a lifeline, with its ends.
    Edge,
    /// Text of the diagram.
    Label,
    /// The frame round a group of nodes, and its title.
    Group,
    /// Nothing: spaces only.
    Blank,
}

/// Part of a row with one role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Its characters. None is one that [`pathlamp_text::is_unsafe`] holds.
    pub text: String,
    /// What it is part of.
    pub role: Role,
}

/// A diagram as rows of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextDrawing {
    /// The rows from the top, at least one.
    pub rows: Vec<Vec<Run>>,
    /// The width of the widest row, in cells.
    pub width: usize,
}

/// Why a diagram was not drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotDrawn {
    /// A kind of diagram that is not drawn as text.
    Unsupported,
    /// Not a diagram, one with an error in it, or one with nothing to draw.
    Invalid,
    /// Over a limit on its size or on the work it takes, wider than any
    /// drawing can be, or with a line that finds no way past its nodes.
    TooLarge,
    /// It does not fit the width.
    TooNarrow {
        /// A width it does fit, more than the one asked for.
        needs: usize,
    },
}

/// Draws the mermaid diagram in `source`, no wider than `width` cells.
///
/// The same input gives the same rows. A hard diagram can take longer
/// than a frame, so a client with a main loop calls this in a job.
pub fn mermaid_text(source: &str, width: usize, glyphs: Glyphs) -> Result<TextDrawing, NotDrawn> {
    if source.len() > MAX_SOURCE {
        return Err(NotDrawn::TooLarge);
    }
    mermaid::Diagram::new(source, glyphs).fitted(width)
}
