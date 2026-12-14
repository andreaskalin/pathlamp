//! Formatted data: JSON, JSON Lines and XML text into rows that each show a
//! range of the text, and the nesting depth of every line.
//!
//! This is a pure crate that performs no I/O. It knows nothing of the
//! document model, of widths or of colours: a [`Row`] is a list of
//! [`Piece`]s, and a piece is a byte range of the text it came from, so
//! nothing ever has to guess where a row came from.

mod json;
mod kind;
mod outline;
mod plan;
mod shown;
mod xml;

pub use kind::Kind;
pub use outline::{Entry, outline};
pub use plan::{Class, Piece, Plan, Row, Stopped, plan};
pub use shown::shown;
