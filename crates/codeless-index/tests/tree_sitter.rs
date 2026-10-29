//! The tree-sitter symbol source: the ten grammars and their tags
//! queries, behind the `tree-sitter` feature.
#![cfg(feature = "tree-sitter")]

use std::fs;
use std::ops::Range;

use codeless_index::{Found, SymbolSource, TreeSitterSource, located};
use codeless_model::{Symbol, SymbolKind, SymbolRole};
use codeless_text::TextStore;
use proptest::prelude::*;

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/code/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(path).unwrap()
}

/// The fixtures of the covered languages: file, language id, and the
/// names its header lists that the grammar's query has no pattern for.
const COVERED: [(&str, &str, &[&str]); 10] = [
    // Rust's query has no constants, and a trait's `fn area(&self);`
    // is a signature, not a function item.
    ("symbols.rs", "rust", &["UNIT", "area"]),
    ("symbols.py", "python", &[]),
    // TypeScript's query has no type aliases.
    ("symbols.ts", "typescript", &["Pair"]),
    ("symbols.js", "javascript", &[]),
    // Go's query has no constants and no interface methods.
    ("symbols.go", "go", &["Unit"]),
    // C's query has no macros.
    ("symbols.c", "c", &["MAX_POINTS", "SQUARE"]),
    // C++'s query has no macros and no namespaces.
    ("symbols.cpp", "cpp", &["LIMIT", "geometry"]),
    // Java's query has no packages, enums, constants or constructors.
    (
        "symbols.java",
        "java",
        &["shapes", "Color", "GREEN", "UNIT"],
    ),
    ("symbols.sh", "shell", &[]),
    ("symbols.toml", "toml", &[]),
];

/// The names a fixture's header lists under "Definitions:".
fn header(text: &str) -> Vec<String> {
    let mut lines = text
        .lines()
        .map(|line| line.trim_start_matches(['/', '#', ' ']))
        .skip_while(|line| *line != "Definitions:")
        .skip(1);
    let mut names = Vec::new();
    while let Some(line) = lines.next().filter(|line| !line.is_empty()) {
        let (_, name) = line.split_once(' ').unwrap();
        names.push(name.to_owned());
    }
    names
}

fn definitions(found: &[Found]) -> Vec<&str> {
    found
        .iter()
        .filter(|found| found.role == SymbolRole::Definition)
        .map(|found| found.name.as_str())
        .collect()
}

fn symbols(file: &str, language: &str) -> (String, Vec<Found>) {
    let text = fixture(file);
    let found = TreeSitterSource::shipped()
        .symbols(file, language, &text)
        .unwrap_or_else(|| panic!("{language} is covered"));
    (text, found)
}

fn outline(file: &str, language: &str) -> Vec<Symbol> {
    let (text, found) = symbols(file, language);
    located(file, &TextStore::from_bytes(text.as_bytes()), found)
}

fn find<'a>(symbols: &'a [Symbol], name: &str) -> &'a Symbol {
    symbols
        .iter()
        .find(|s| s.name == name && s.role == SymbolRole::Definition)
        .unwrap_or_else(|| panic!("no definition {name}"))
}

#[test]
fn each_fixture_has_the_definitions_its_header_lists_but_those_its_query_cannot_find() {
    for (file, language, missing) in COVERED {
        let (text, found) = symbols(file, language);
        let found = definitions(&found);
        for name in header(&text) {
            assert_eq!(
                found.contains(&name.as_str()),
                !missing.contains(&name.as_str()),
                "{file}: {name} in {found:?}"
            );
        }
    }
}

#[test]
fn every_definition_has_an_extent_around_its_name() {
    for (file, language, _) in COVERED {
        let (text, found) = symbols(file, language);
        assert!(!found.is_empty(), "{file}");
        for found in found.iter().filter(|f| f.role == SymbolRole::Definition) {
            let extent = found.extent.clone().expect("an extent");
            assert!(extent.start <= found.range.start && found.range.end <= extent.end);
            assert!(extent.end <= text.len());
            assert_eq!(text[found.range.clone()], found.name, "{file}");
        }
    }
}

#[test]
fn symbols_are_in_source_order() {
    for (file, language, _) in COVERED {
        let (_, found) = symbols(file, language);
        let starts: Vec<_> = found.iter().map(|f| f.range.start).collect();
        assert!(starts.is_sorted(), "{file}: {starts:?}");
    }
}

#[test]
fn a_method_is_a_method_one_level_inside_its_class_or_impl() {
    for (file, language, class, methods) in [
        ("symbols.rs", "rust", "Point", &["new", "norm"][..]),
        ("symbols.py", "python", "Counter", &["__init__", "bump"]),
        (
            "symbols.js",
            "javascript",
            "Queue",
            &["constructor", "push"],
        ),
        ("symbols.java", "java", "Symbols", &["norm"]),
    ] {
        let symbols = outline(file, language);
        assert_eq!(find(&symbols, class).level, 1, "{file}");
        for method in methods {
            let symbol = find(&symbols, method);
            assert_eq!(
                (symbol.kind, symbol.level),
                (SymbolKind::Method, 2),
                "{file}: {method}"
            );
        }
    }
}

#[test]
fn a_top_level_function_is_a_function_at_level_one() {
    for (file, language, function) in [
        ("symbols.rs", "rust", "main"),
        ("symbols.py", "python", "greet"),
        ("symbols.js", "javascript", "drain"),
        ("symbols.go", "go", "main"),
        ("symbols.c", "c", "main"),
        ("symbols.sh", "shell", "main"),
    ] {
        let symbols = outline(file, language);
        let symbol = find(&symbols, function);
        assert_eq!(
            (symbol.kind, symbol.level),
            (SymbolKind::Function, 1),
            "{file}"
        );
    }
}

#[test]
fn calls_are_references() {
    let (_, found) = symbols("symbols.rs", "rust");
    let calls: Vec<_> = found
        .iter()
        .filter(|f| f.role == SymbolRole::Reference && f.kind == SymbolKind::Function)
        .map(|f| f.name.as_str())
        .collect();
    for name in ["scaled", "norm", "new", "total"] {
        assert!(calls.contains(&name), "{name} in {calls:?}");
    }
}

#[test]
fn the_shell_query_finds_functions_in_both_forms_and_calls() {
    let symbols = outline("symbols.sh", "shell");
    let definitions: Vec<_> = symbols
        .iter()
        .filter(|s| s.role == SymbolRole::Definition)
        .map(|s| (s.name.as_str(), s.kind, s.level))
        .collect();
    assert_eq!(
        definitions,
        [
            ("greet", SymbolKind::Function, 1),
            ("cleanup", SymbolKind::Function, 1),
            ("main", SymbolKind::Function, 1),
        ]
    );
    let calls: Vec<_> = symbols
        .iter()
        .filter(|s| s.role == SymbolRole::Reference)
        .map(|s| (s.name.as_str(), s.kind, s.location.pos.line))
        .collect();
    for call in [
        ("greet", SymbolKind::Function, 19),
        ("cleanup", SymbolKind::Function, 20),
        ("main", SymbolKind::Function, 23),
    ] {
        assert!(calls.contains(&call), "{call:?} in {calls:?}");
    }
}

#[test]
fn the_toml_query_finds_tables_as_sections_and_keys_as_variables_inside_them() {
    let symbols = outline("symbols.toml", "toml");
    let definitions: Vec<_> = symbols
        .iter()
        .map(|s| (s.name.as_str(), s.kind, s.level))
        .collect();
    use SymbolKind::{Section, Variable};
    assert_eq!(
        definitions,
        [
            ("package", Section, 1),
            ("name", Variable, 2),
            ("version", Variable, 2),
            ("dependencies", Section, 1),
            ("serde", Variable, 2),
            ("version", Variable, 3),
            ("features", Variable, 3),
            ("profile.release", Section, 1),
            ("lto", Variable, 2),
            ("bin", Section, 1),
            ("name", Variable, 2),
            ("path", Variable, 2),
        ]
    );
}

#[test]
fn julia_csharp_and_languages_without_a_grammar_are_not_covered() {
    let source = TreeSitterSource::shipped();
    assert_eq!(
        source.symbols("symbols.jl", "julia", &fixture("symbols.jl")),
        None
    );
    assert_eq!(
        source.symbols("symbols.cs", "csharp", &fixture("symbols.cs")),
        None
    );
    assert_eq!(source.symbols("a.md", "markdown", "# Title\n"), None);
    assert_eq!(source.symbols("a", "klingon", "x\n"), None);
    assert_eq!(source.symbols("a.rs", "rust", ""), Some(Vec::new()));
}

/// A React component: TSX, which the TypeScript grammar reads wrongly.
const COMPONENT: &str = "\
interface Props {
    name: string;
}

function Greeting(props: Props) {
    return <div className=\"greeting\">{props.name}</div>;
}

class Panel {
    render() {
        return <Greeting name=\"a\" />;
    }
}

function after() {
    return 1;
}
";

#[test]
fn a_tsx_file_is_parsed_with_the_tsx_grammar() {
    let source = TreeSitterSource::shipped();
    let tsx = source
        .symbols("/p/App.tsx", "typescript", COMPONENT)
        .unwrap();
    assert_eq!(
        definitions(&tsx),
        ["Props", "Greeting", "Panel", "render", "after"]
    );
    let ts = source
        .symbols("/p/App.ts", "typescript", COMPONENT)
        .unwrap();
    assert_ne!(ts, tsx, "the TypeScript grammar does not read JSX");
}

#[test]
fn a_ts_file_with_an_angle_bracket_cast_is_parsed_with_the_typescript_grammar() {
    let text = "const width = <number>input;\n\nfunction after() {\n    return width;\n}\n";
    let source = TreeSitterSource::shipped();
    let ts = source.symbols("/p/cast.ts", "typescript", text).unwrap();
    assert_eq!(definitions(&ts), ["after"]);
    let tsx = source.symbols("/p/cast.tsx", "typescript", text).unwrap();
    assert_ne!(tsx, ts, "TSX reads the cast as an element");
}

#[test]
fn the_id_names_tree_sitter_and_is_stable() {
    let id = TreeSitterSource::shipped().id();
    assert!(id.starts_with("tree-sitter/"), "{id}");
    assert_eq!(id, TreeSitterSource::shipped().id());
}

/// Every range of `found` lies inside `text`, on character
/// boundaries, its name inside its extent.
fn check_ranges(text: &str, found: &[Found]) -> Result<(), TestCaseError> {
    let inside = |range: &Range<usize>| {
        range.start <= range.end
            && range.end <= text.len()
            && text.is_char_boundary(range.start)
            && text.is_char_boundary(range.end)
    };
    for found in found {
        prop_assert!(inside(&found.range), "{found:?}");
        prop_assert!(!found.range.is_empty(), "{found:?}");
        prop_assert_eq!(&text[found.range.clone()], found.name.as_str());
        if let Some(extent) = &found.extent {
            prop_assert!(inside(extent), "{found:?}");
            prop_assert!(extent.start <= found.range.start && found.range.end <= extent.end);
        }
    }
    Ok(())
}

/// The level of each symbol is one more than the number of
/// definitions whose extent strictly contains its.
fn check_levels(found: &[Found], symbols: &[Symbol]) -> Result<(), TestCaseError> {
    prop_assert_eq!(found.len(), symbols.len());
    for (this, symbol) in found.iter().zip(symbols) {
        let expected = this.extent.as_ref().map_or(0, |extent| {
            found
                .iter()
                .filter(|other| other.role == SymbolRole::Definition)
                .filter_map(|other| other.extent.as_ref())
                .filter(|other| {
                    other.start <= extent.start && extent.end <= other.end && *other != extent
                })
                .count()
        }) + 1;
        prop_assert_eq!(usize::from(symbol.level), expected, "{:?}", this);
    }
    Ok(())
}

/// Every covered language by a path of its own, TSX among them.
const LANGUAGES: [(&str, &str); 11] = [
    ("a.rs", "rust"),
    ("a.py", "python"),
    ("a.ts", "typescript"),
    ("a.tsx", "typescript"),
    ("a.js", "javascript"),
    ("a.go", "go"),
    ("a.c", "c"),
    ("a.cpp", "cpp"),
    ("A.java", "java"),
    ("a.sh", "shell"),
    ("a.toml", "toml"),
];

#[test]
fn every_fixtures_symbols_are_inside_their_extents_at_the_level_of_their_nesting() {
    for (file, language, _) in COVERED {
        let (text, found) = symbols(file, language);
        check_ranges(&text, &found).unwrap();
        let symbols = located(file, &TextStore::from_bytes(text.as_bytes()), found.clone());
        check_levels(&found, &symbols).unwrap();
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_text_in_any_covered_language_gives_ranges_inside_it(
        which in 0..LANGUAGES.len(),
        text in any::<String>(),
    ) {
        let (path, language) = LANGUAGES[which];
        let found = TreeSitterSource::shipped().symbols(path, language, &text);
        let found = found.expect("covered");
        check_ranges(&text, &found)?;
    }

    #[test]
    fn code_like_text_gives_ranges_inside_it_and_levels_by_nesting(
        which in 0..LANGUAGES.len(),
        text in "([a-z]{1,6}|[ \n\t(){}\\[\\]<>;:,.=\"'#/*$-]|fn |def |class |function |struct |impl |func |ü|日){0,200}",
    ) {
        let (path, language) = LANGUAGES[which];
        let found = TreeSitterSource::shipped().symbols(path, language, &text).expect("covered");
        check_ranges(&text, &found)?;
        let symbols = located(path, &TextStore::from_bytes(text.as_bytes()), found.clone());
        check_levels(&found, &symbols)?;
    }
}

/// The fixture of `file` repeated to 20 000 lines.
fn large(file: &str) -> Vec<char> {
    let text = fixture(file);
    let lines = text.lines().count();
    text.repeat(20_000 / lines + 1).chars().collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10))]

    #[test]
    fn a_large_fixture_with_characters_flipped_gives_ranges_inside_it(
        which in 0..COVERED.len(),
        flips in proptest::collection::vec((any::<prop::sample::Index>(), any::<char>()), 1..200),
    ) {
        let (file, language, _) = COVERED[which];
        let mut chars = large(file);
        for (at, c) in flips {
            let at = at.index(chars.len());
            chars[at] = c;
        }
        let text: String = chars.into_iter().collect();
        let found = TreeSitterSource::shipped().symbols(file, language, &text).expect("covered");
        check_ranges(&text, &found)?;
    }
}
