//! The terminal: capabilities, style degradation, the terminal
//! lifecycle, and clipboard and hyperlink output. The only crate that
//! writes escape sequences.

mod caps;

pub use caps::{
    Caps, CapsReport, ColorDepth, KeyboardProtocol, Multiplexer, Overrides, Source, Sources,
    UnderlineStyle, Unicode, detect,
};
pub mod lifecycle;
pub mod suspend;
