//! Who calls a function and what it calls, from the extents of the
//! definitions of a file. Pure: the symbols of one file are given as a
//! slice, in any order.

use codeless_model::Symbol;

/// One call site, and the definition it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The reference that calls.
    pub site: Symbol,
    /// The innermost function or method whose extent holds the site.
    pub within: Symbol,
}

/// The innermost function or method of `symbols` whose extent holds
/// `offset`.
pub fn enclosing(symbols: &[Symbol], offset: usize) -> Option<&Symbol> {
    let _ = (symbols, offset);
    None
}

/// The calls of `name` in the file whose symbols are `symbols`, in
/// source order: each reference called `name` that is a call and has
/// a function or method around it.
pub fn callers_in(symbols: &[Symbol], name: &str) -> Vec<Call> {
    let _ = (symbols, name);
    Vec::new()
}

/// The calls inside the definitions called `name` of the file whose
/// symbols are `symbols`, a definition at a time in source order, the
/// calls of each in source order.
pub fn callees_in(symbols: &[Symbol], name: &str) -> Vec<Call> {
    let _ = (symbols, name);
    Vec::new()
}
