//! Key notation, sequences, contexts and layered resolution.
//!
//! This is a pure crate that performs no I/O.

mod context;
mod key;
mod layers;
mod profile;
mod sequence;

pub use context::{Context, ContextParseError, ContextStack, ContextView, Keymap};
pub use key::{Key, KeyCode, KeyParseError, Modifiers, format, parse};
pub use layers::{Effective, Entry, Layer, Layers, Origin, notation};
pub use profile::{
    DEFAULT_PROFILE, LoadError, LoadErrorKind, Loaded, PROFILE_NAMES, RawEntry, base, load,
    profile, shipped_files,
};
pub use sequence::{
    BindError, Bindings, DEFAULT_TIMEOUT, KeyLookup, Lookup, MAX_COUNT, Outcome, Resolution,
    Resolver,
};
