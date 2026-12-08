//! Who calls a function and what it calls, from the extents of the
//! definitions of a file. Pure: the symbols of one file are given as a
//! slice, in any order.

use codeless_model::{Symbol, SymbolKind, SymbolRole};

/// One call site, and the definition it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The reference that calls.
    pub site: Symbol,
    /// The innermost function or method whose extent holds the site.
    pub within: Symbol,
}

/// Whether `symbol` is a call: a reference of kind function, which is
/// what a source's `@reference.call` is.
fn is_call(symbol: &Symbol) -> bool {
    symbol.role == SymbolRole::Reference && symbol.kind == SymbolKind::Function
}

/// Whether the extent of `symbol` holds `offset`; the end is exclusive.
fn holds(symbol: &Symbol, offset: usize) -> bool {
    symbol
        .extent
        .is_some_and(|extent| extent.start.offset <= offset && offset < extent.end.offset)
}

/// The innermost function or method of `symbols` whose extent holds
/// `offset`.
pub fn enclosing(symbols: &[Symbol], offset: usize) -> Option<&Symbol> {
    symbols
        .iter()
        .filter(|symbol| {
            symbol.role == SymbolRole::Definition
                && matches!(symbol.kind, SymbolKind::Function | SymbolKind::Method)
                && holds(symbol, offset)
        })
        .min_by_key(|symbol| {
            symbol
                .extent
                .map_or(usize::MAX, |extent| extent.end.offset - extent.start.offset)
        })
}

/// The calls of `name` in the file whose symbols are `symbols`, in
/// source order: each reference called `name` that is a call and has
/// a function or method around it.
pub fn callers_in(symbols: &[Symbol], name: &str) -> Vec<Call> {
    let mut calls: Vec<Call> = symbols
        .iter()
        .filter(|symbol| is_call(symbol) && symbol.name == name)
        .filter_map(|site| {
            enclosing(symbols, site.location.pos.offset).map(|within| Call {
                site: site.clone(),
                within: within.clone(),
            })
        })
        .collect();
    calls.sort_by_key(|call| call.site.location.pos.offset);
    calls
}

/// The calls inside the definitions called `name` of the file whose
/// symbols are `symbols`, a definition at a time in source order, the
/// calls of each in source order.
pub fn callees_in(symbols: &[Symbol], name: &str) -> Vec<Call> {
    let mut definitions: Vec<&Symbol> = symbols
        .iter()
        .filter(|symbol| {
            symbol.role == SymbolRole::Definition && symbol.name == name && symbol.extent.is_some()
        })
        .collect();
    definitions.sort_by_key(|symbol| symbol.location.pos.offset);
    let mut found = Vec::new();
    for within in definitions {
        let mut sites: Vec<&Symbol> = symbols
            .iter()
            .filter(|symbol| is_call(symbol) && holds(within, symbol.location.pos.offset))
            .collect();
        sites.sort_by_key(|symbol| symbol.location.pos.offset);
        found.extend(sites.into_iter().map(|site| Call {
            site: site.clone(),
            within: within.clone(),
        }));
    }
    found
}
