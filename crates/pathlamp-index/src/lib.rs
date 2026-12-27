//! The project symbol index (`docs/architecture.md`, Symbols; P50):
//! every symbol of a tree's files, findable by name.
//!
//! * A [`SymbolSource`] finds the symbols of one text. [`ScopeSource`]
//!   is the scope tier: the highlighter's scopes, by the rule files.
//!   With the `tree-sitter` feature, [`TreeSitterSource`] is the
//!   tags of ten tree-sitter grammars.
//! * An [`Index`] holds what the sources found, by file and by name.
//! * The [`cache`] keeps an index on disk between processes, one JSON
//!   file per root, safe to delete at any time.
//! * A [`Provider`] is a source of symbols beside the files, such as an
//!   external index, ranked by [`Tier`]; [`merge`] joins the answers.
//!   A [`TagsFile`] reads a ctags `tags` file, which a provider answers
//!   from; [`codegraph`] reads what the `codegraph` program prints.
//!
//! The crate reads no environment: the cache directory is an argument.
//! Walking the tree and reading its files is the caller's.

pub mod cache;
pub mod calls;
pub mod codegraph;
mod index;
mod provider;
mod rank;
mod source;
mod sources;
mod tags;
#[cfg(feature = "tree-sitter")]
mod tree_sitter;

pub use index::{FileEntry, Index, Match, Stamp};
pub use provider::{
    Answer, Answered, Candidate, Hint, Merged, Provider, Query, Tier, merge, source_names,
};
pub use rank::rank;
pub use source::{Found, ScopeSource, SymbolSource, SymbolSpan, located};
pub use sources::{QueryInfo, QueryIssue, READS_QUERIES, SourceName, Sources, UserQuery};
pub use tags::{TaggedFiles, TagsFile, TagsFound};
#[cfg(feature = "tree-sitter")]
pub use tree_sitter::TreeSitterSource;

/// A hash of `parts` that is the same in every build and on every
/// system (FNV-1a, 64 bits), each part ended so that two lists of
/// parts with the same bytes in all differ. For naming a cache, not
/// against anyone: a collision costs a rebuilt index.
fn hash<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    for part in parts {
        for byte in part.iter().chain(&[0xff]) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(PRIME);
        }
    }
    hash
}
