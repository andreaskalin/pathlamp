//! The project symbol index (`docs/architecture.md`, Symbols; P50):
//! every symbol of a tree's files, findable by name.
//!
//! * A [`SymbolSource`] finds the symbols of one text. [`ScopeSource`]
//!   is the scope tier: the highlighter's scopes, by the rule files.
//! * An [`Index`] holds what the sources found, by file and by name.
//! * The [`cache`] keeps an index on disk between processes, one JSON
//!   file per root, safe to delete at any time.
//!
//! The crate reads no environment: the cache directory is an argument.
//! Walking the tree and reading its files is the caller's.

pub mod cache;
mod index;
mod source;

pub use index::{FileEntry, Index, Match, Stamp};
pub use source::{ScopeSource, SymbolSource, SymbolSpan, located};
