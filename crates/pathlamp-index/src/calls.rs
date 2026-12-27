//! Who calls a function and what it calls, from the extents of the
//! definitions of a file. Pure: the symbols of one file are given as a
//! slice, in any order.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use pathlamp_model::{Symbol, SymbolKind, SymbolRole};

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

/// Whether `symbol` is the definition of a function or a method.
fn is_function(symbol: &Symbol) -> bool {
    symbol.role == SymbolRole::Definition
        && matches!(symbol.kind, SymbolKind::Function | SymbolKind::Method)
}

/// The innermost function or method of `symbols` whose extent holds
/// `offset`: the shortest, and of those the first. For many offsets in one
/// file [`callers_in`] goes through the symbols once.
pub fn enclosing(symbols: &[Symbol], offset: usize) -> Option<&Symbol> {
    symbols
        .iter()
        .filter(|symbol| is_function(symbol) && holds(symbol, offset))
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
    let mut sites: Vec<&Symbol> = symbols
        .iter()
        .filter(|symbol| is_call(symbol) && symbol.name == name)
        .collect();
    sites.sort_by_key(|site| site.location.pos.offset);
    // The start, end and place of each function, by its start.
    let mut functions: Vec<(usize, usize, usize)> = symbols
        .iter()
        .enumerate()
        .filter(|(_, symbol)| is_function(symbol))
        .filter_map(|(n, symbol)| {
            let extent = symbol.extent?;
            let (start, end) = (extent.start.offset, extent.end.offset);
            (start < end).then_some((start, end, n))
        })
        .collect();
    functions.sort_unstable();
    let mut functions = functions.into_iter().peekable();
    // Those that begin before the site, the innermost on top. One that has
    // ended holds no later site either, so it goes for good.
    let mut begun = BinaryHeap::new();
    let mut calls = Vec::new();
    for site in sites {
        let offset = site.location.pos.offset;
        while let Some((start, end, n)) = functions.next_if(|(start, ..)| *start <= offset) {
            begun.push(Reverse((end - start, n, end)));
        }
        while begun
            .peek()
            .is_some_and(|Reverse((.., end))| *end <= offset)
        {
            begun.pop();
        }
        if let Some(Reverse((_, n, _))) = begun.peek() {
            calls.push(Call {
                site: site.clone(),
                within: symbols[*n].clone(),
            });
        }
    }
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
    let mut sites: Vec<&Symbol> = symbols.iter().filter(|symbol| is_call(symbol)).collect();
    sites.sort_by_key(|symbol| symbol.location.pos.offset);
    let mut found = Vec::new();
    for within in definitions {
        let Some(extent) = within.extent else {
            continue;
        };
        let from = sites.partition_point(|site| site.location.pos.offset < extent.start.offset);
        let inside = sites[from..]
            .iter()
            .take_while(|site| site.location.pos.offset < extent.end.offset);
        found.extend(inside.map(|&site| Call {
            site: site.clone(),
            within: within.clone(),
        }));
    }
    found
}
