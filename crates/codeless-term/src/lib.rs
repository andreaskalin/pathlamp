//! The terminal: capabilities, style degradation, the terminal
//! lifecycle, frame output, and clipboard and hyperlink output. The only
//! crate that writes escape sequences.

mod caps;
mod degrade;

pub use caps::{
    Caps, CapsReport, ColorDepth, KeyboardProtocol, Multiplexer, Overrides, Source, Sources,
    UnderlineStyle, Unicode, detect,
};
pub use degrade::{Decoration, Degraded, degrade};
pub mod frame;
pub mod lifecycle;
pub mod suspend;
