//! Key notation, sequences, contexts and layered resolution.
//!
//! This is a pure crate that performs no I/O.

mod key;

pub use key::{Key, KeyCode, KeyParseError, Modifiers, format, parse};
