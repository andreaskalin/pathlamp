//! Callers and callees from extents: the innermost function around a
//! call, one entry per call site, and the two directions asked of the
//! same symbols.

use pathlamp_index::calls::{Call, callees_in, callers_in, enclosing};
use pathlamp_model::{Location, Symbol, SymbolKind, SymbolRole};
use pathlamp_text::{Pos, Range};
use proptest::prelude::*;

/// A position at `offset` on line 1; only offsets matter here.
fn pos(offset: usize) -> Pos {
    Pos {
        offset,
        line: 1,
        col: offset + 1,
    }
}

fn definition(name: &str, kind: SymbolKind, start: usize, end: usize) -> Symbol {
    Symbol {
        name: name.to_owned(),
        kind,
        role: SymbolRole::Definition,
        location: Location::new("a.py", pos(start)),
        extent: Some(Range {
            start: pos(start),
            end: pos(end),
        }),
        level: 1,
        stale: None,
    }
}

fn function(name: &str, start: usize, end: usize) -> Symbol {
    definition(name, SymbolKind::Function, start, end)
}

fn reference(name: &str, kind: SymbolKind, at: usize) -> Symbol {
    Symbol {
        name: name.to_owned(),
        kind,
        role: SymbolRole::Reference,
        location: Location::new("a.py", pos(at)),
        extent: None,
        level: 1,
        stale: None,
    }
}

fn call(name: &str, at: usize) -> Symbol {
    reference(name, SymbolKind::Function, at)
}

/// `(site offset, caller name)` of each call.
fn pairs(calls: &[Call]) -> Vec<(usize, &str)> {
    calls
        .iter()
        .map(|c| (c.site.location.pos.offset, c.within.name.as_str()))
        .collect()
}

#[test]
fn the_innermost_function_around_an_offset_is_the_enclosing_one() {
    let symbols = [
        function("outer", 0, 100),
        function("inner", 20, 40),
        function("later", 100, 120),
    ];
    assert_eq!(
        enclosing(&symbols, 25).map(|s| s.name.as_str()),
        Some("inner")
    );
    assert_eq!(
        enclosing(&symbols, 50).map(|s| s.name.as_str()),
        Some("outer")
    );
    assert_eq!(
        enclosing(&symbols, 0).map(|s| s.name.as_str()),
        Some("outer")
    );
}

#[test]
fn an_extent_ends_before_its_end_offset() {
    let symbols = [function("f", 10, 20)];
    assert!(enclosing(&symbols, 19).is_some());
    assert!(enclosing(&symbols, 20).is_none());
    assert!(enclosing(&symbols, 9).is_none());
}

#[test]
fn only_a_function_or_a_method_with_an_extent_encloses() {
    let mut no_extent = function("bare", 0, 100);
    no_extent.extent = None;
    let symbols = [
        definition("Klass", SymbolKind::Class, 0, 100),
        no_extent,
        reference("r", SymbolKind::Function, 5),
        definition("m", SymbolKind::Method, 10, 30),
    ];
    assert_eq!(enclosing(&symbols, 15).map(|s| s.name.as_str()), Some("m"));
    assert_eq!(enclosing(&symbols, 50), None);
}

#[test]
fn each_call_of_a_name_is_one_entry_with_the_function_around_it() {
    let symbols = [
        function("bump", 0, 10),
        function("a", 20, 40),
        call("bump", 25),
        call("bump", 30),
        function("b", 50, 70),
        call("bump", 60),
        call("other", 61),
    ];
    assert_eq!(
        pairs(&callers_in(&symbols, "bump")),
        [(25, "a"), (30, "a"), (60, "b")]
    );
}

#[test]
fn a_call_with_no_function_around_it_has_no_caller_and_a_non_call_is_no_call() {
    let symbols = [
        function("f", 10, 30),
        call("bump", 5),
        reference("bump", SymbolKind::Class, 15),
        call("bump", 40),
    ];
    assert_eq!(callers_in(&symbols, "bump"), []);
}

#[test]
fn a_function_that_calls_itself_is_its_own_caller() {
    let symbols = [function("walk", 0, 50), call("walk", 20)];
    assert_eq!(pairs(&callers_in(&symbols, "walk")), [(20, "walk")]);
}

#[test]
fn the_callees_of_a_name_are_the_calls_inside_its_extent_not_its_callers() {
    let symbols = [
        function("run", 0, 40),
        call("step", 10),
        call("step", 20),
        function("main", 50, 90),
        call("run", 60),
        call("other", 70),
    ];
    assert_eq!(
        pairs(&callees_in(&symbols, "run")),
        [(10, "run"), (20, "run")]
    );
    assert_eq!(pairs(&callers_in(&symbols, "run")), [(60, "main")]);
}

#[test]
fn a_definition_with_no_extent_has_no_callees_and_two_definitions_each_have_theirs() {
    let mut bare = function("run", 0, 40);
    bare.extent = None;
    let symbols = [bare.clone(), call("x", 10)];
    assert_eq!(callees_in(&symbols, "run"), []);

    let symbols = [
        function("run", 0, 40),
        call("x", 10),
        function("run", 50, 90),
        call("y", 60),
    ];
    assert_eq!(
        pairs(&callees_in(&symbols, "run")),
        [(10, "run"), (60, "run")]
    );
}

#[test]
fn the_calls_in_a_function_nested_in_the_one_asked_are_its_callees_too() {
    let symbols = [
        function("run", 0, 100),
        function("helper", 20, 40),
        call("x", 30),
    ];
    let calls = callees_in(&symbols, "run");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].within.name, "run");
    assert_eq!(calls[0].site.name, "x");
}

proptest! {
    #[test]
    fn every_caller_holds_its_call_in_its_extent_and_is_the_innermost(
        defs in proptest::collection::vec((0usize..200, 1usize..80), 0..8),
        calls in proptest::collection::vec(0usize..300, 0..12),
    ) {
        let mut symbols: Vec<Symbol> = defs
            .iter()
            .enumerate()
            .map(|(n, (start, len))| function(&format!("f{n}"), *start, start + len))
            .collect();
        symbols.extend(calls.iter().map(|at| call("target", *at)));
        for found in callers_in(&symbols, "target") {
            let extent = found.within.extent.unwrap();
            let at = found.site.location.pos.offset;
            prop_assert!(extent.start.offset <= at && at < extent.end.offset);
            for other in &symbols {
                if let Some(e) = other.extent && e.start.offset <= at && at < e.end.offset {
                    prop_assert!(
                        e.end.offset - e.start.offset >= extent.end.offset - extent.start.offset
                    );
                }
            }
            prop_assert_eq!(found.site.name, "target");
        }
        let covered = |at: usize| symbols.iter().any(|s| {
            s.extent.is_some_and(|e| e.start.offset <= at && at < e.end.offset)
        });
        let expected = calls.iter().filter(|at| covered(**at)).count();
        prop_assert_eq!(callers_in(&symbols, "target").len(), expected);
    }
}

#[test]
fn a_class_or_a_reference_inside_a_function_is_not_the_enclosing_one() {
    let mut reference_with_extent = reference("ref", SymbolKind::Function, 12);
    reference_with_extent.extent = Some(Range {
        start: pos(12),
        end: pos(18),
    });
    let symbols = [
        function("outer", 0, 100),
        definition("Inner", SymbolKind::Class, 10, 20),
        definition("var", SymbolKind::Variable, 11, 19),
        reference_with_extent,
    ];
    assert_eq!(
        enclosing(&symbols, 15).map(|s| s.name.as_str()),
        Some("outer")
    );
}

#[test]
fn a_call_at_the_start_of_a_definition_is_inside_it_and_one_at_its_end_is_not() {
    let symbols = [
        function("target", 10, 20),
        call("start", 10),
        call("last", 19),
        call("end", 20),
        call("before", 9),
    ];
    let found = callees_in(&symbols, "target");
    let inside: Vec<&str> = found.iter().map(|c| c.site.name.as_str()).collect();
    assert_eq!(inside, ["start", "last"]);
}

proptest! {
    /// Whatever way the function around a call is found.
    #[test]
    fn guard_the_callers_are_what_enclosing_gives_for_each_call(
        defs in proptest::collection::vec((0usize..60, 1usize..40), 0..12),
        calls in proptest::collection::vec(0usize..80, 0..12),
    ) {
        // Extents that cross, or are the same, too: a cache can have any.
        let mut symbols: Vec<Symbol> = defs
            .iter()
            .enumerate()
            .map(|(n, (start, length))| function(&format!("f{n}"), *start, start + length))
            .collect();
        symbols.extend(calls.iter().map(|at| call("g", *at)));
        let mut sites = calls.clone();
        sites.sort_unstable();
        let expected: Vec<(usize, String)> = sites
            .into_iter()
            .filter_map(|at| Some((at, enclosing(&symbols, at)?.name.clone())))
            .collect();
        let found: Vec<(usize, String)> = callers_in(&symbols, "g")
            .into_iter()
            .map(|found| (found.site.location.pos.offset, found.within.name))
            .collect();
        prop_assert_eq!(found, expected);
    }
}

/// `sym.callers` asks on the main loop. Looked for among all the symbols
/// for each call, the function around it takes minutes. (Story
/// tags-and-ignores-in-bounds, found by the review.)
#[test]
fn a_hundred_thousand_calls_have_their_callers_soon() {
    let mut symbols = Vec::new();
    for n in 0..1000 {
        symbols.push(function(&format!("f{n}"), n * 1000, n * 1000 + 999));
        symbols.extend((1..=100).map(|at| call("g", n * 1000 + at)));
    }
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(callers_in(&symbols, "g"));
    });
    let found = wait
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the callers are found");
    assert_eq!(found.len(), 100_000);
    assert_eq!(found[99_999].within.name, "f999");
}
