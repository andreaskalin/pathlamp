//! Key notation, sequences, contexts and layered resolution.
//!
//! This is a pure crate that performs no I/O.

mod context;
mod key;
mod labels;
mod layers;
mod lint;
mod profile;
mod sequence;
mod user;

pub use context::{Context, ContextParseError, ContextStack, ContextView, Keymap};
pub use key::{Key, KeyCode, KeyParseError, Modifiers, format, parse};
pub use labels::{Label, Labels, LabelsError, labels, load_labels};
pub use layers::{Effective, Entry, Layer, Layers, Origin, notation};
pub use lint::{LintError, Problem, Report, lint, lint_labels, lint_shipped, lint_text, lint_user};
pub use profile::{
    DEFAULT_PROFILE, LoadError, LoadErrorKind, Loaded, PROFILE_NAMES, RawEntry, base, load,
    profile, shipped_files,
};
pub use sequence::{
    BindError, Bindings, DEFAULT_TIMEOUT, KeyLookup, Lookup, MAX_COUNT, Outcome, Resolution,
    Resolver,
};
pub use user::{UserIssue, UserKeys, load_user};
