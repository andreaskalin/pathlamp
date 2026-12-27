//! The terminal: capabilities, queries and the input they are answered
//! on, style degradation, the terminal lifecycle, frame output, and
//! clipboard, hyperlink and window title output. The only crate that writes escape
//! sequences.

mod caps;
mod degrade;

pub use caps::{
    Background, Caps, CapsReport, CellSize, ColorDepth, ColorMode, GlyphSet, Images,
    KeyboardProtocol, Multiplexer, Overrides, Source, Sources, UnderlineStyle, Unicode, detect,
    detect_on,
};
pub use degrade::{Decoration, Degraded, degrade};
pub mod clipboard;
pub mod frame;
pub mod hyperlink;
pub mod input;
pub mod lifecycle;
pub mod mouse;
mod output;
mod panics;
pub mod pictures;
pub mod query;
pub mod sgr;
pub mod suspend;
pub mod title;

/// The size of the terminal on standard output, as the kernel reports
/// it now; see [`suspend::Size`]. An error when standard output is not
/// a terminal.
pub fn size() -> std::io::Result<suspend::Size> {
    pathlamp_platform::tty::size()
}
