//! The tree-sitter symbol source: the ten grammars and their tags
//! queries, behind the `tree-sitter` feature.
#![cfg(feature = "tree-sitter")]

use std::fs;
use std::ops::Range;

use pathlamp_index::{Found, SymbolSource, TreeSitterSource, located};
use pathlamp_model::{Symbol, SymbolKind, SymbolRole};
use pathlamp_text::TextStore;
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
    ("symbols.ts", "typescript", &[]),
    // JavaScript's query leaves out constructors.
    ("symbols.js", "javascript", &["constructor"]),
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
    text.lines()
        .map(|line| line.trim_start_matches(['/', '#']))
        .skip_while(|line| line.trim() != "Definitions:")
        .skip(1)
        .map_while(|line| line.strip_prefix("   "))
        .map(|line| line.split_once(' ').unwrap().1.to_owned())
        .collect()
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
        ("symbols.js", "javascript", "Queue", &["push"]),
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

/// The definitions of `impls.rs` as `(kind, name, level)`.
fn impls() -> (String, Vec<Symbol>) {
    let text = fixture("impls.rs");
    let found = TreeSitterSource::shipped()
        .symbols("impls.rs", "rust", &text)
        .unwrap();
    let symbols = located("impls.rs", &TextStore::from_bytes(text.as_bytes()), found);
    (text, symbols)
}

#[test]
fn a_rust_impl_block_is_labelled_by_what_it_is_and_holds_its_methods() {
    let (text, symbols) = impls();
    let definitions: Vec<(String, SymbolKind, u8)> = symbols
        .iter()
        .filter(|s| s.role == SymbolRole::Definition)
        .map(|s| (format!("{} {}", s.kind.name(), s.name), s.kind, s.level))
        .collect();
    let listed: Vec<String> = text
        .lines()
        .map(|line| line.trim_start_matches('/'))
        .skip_while(|line| line.trim() != "Definitions, with tree-sitter:")
        .skip(1)
        .map_while(|line| line.strip_prefix("   "))
        .map(str::to_owned)
        .collect();
    assert_eq!(listed.len(), 9, "the fixture's header");
    assert_eq!(
        definitions.iter().map(|d| d.0.clone()).collect::<Vec<_>>(),
        listed
    );
    let levels: Vec<u8> = definitions.iter().map(|d| d.2).collect();
    assert_eq!(levels, [1, 1, 2, 2, 1, 2, 1, 1, 2]);
}

#[test]
fn an_impl_block_is_located_at_impl_and_is_no_definition_of_its_type() {
    let (text, symbols) = impls();
    let points: Vec<&Symbol> = symbols
        .iter()
        .filter(|s| s.name == "Point" && s.role == SymbolRole::Definition)
        .collect();
    assert_eq!(points.len(), 1, "the struct alone: {points:?}");
    assert!(text[..points[0].location.pos.offset].ends_with("struct "));
    let display = find(&symbols, "impl Display for Point");
    let at = text.find("\nimpl Display").unwrap() + 1;
    assert_eq!(display.location.pos.offset, at);
    let extent = display.extent.unwrap();
    assert_eq!(extent.start.offset, at);
    assert!(text[..extent.end.offset].ends_with("}\n}"));
    // The trait's name is a reference, as the crate's query has it.
    assert!(
        symbols
            .iter()
            .any(|s| s.name == "Display" && s.role == SymbolRole::Reference),
        "{symbols:?}"
    );
}

/// A comment between `impl` and the end of the type is no part of the
/// block's label.
#[test]
fn a_comment_inside_an_impl_header_is_left_out_of_its_label() {
    let text = "\
struct Foo;
struct Bar<T>(T);
impl /* SAFETY: checked */ Foo {}
impl<T> // a note
    Bar<T> {}
impl /* outer /* nested */ still */ Clone for Foo {}
";
    let found = TreeSitterSource::shipped()
        .symbols("a.rs", "rust", text)
        .unwrap();
    let blocks: Vec<&str> = found
        .iter()
        .filter(|f| f.role == SymbolRole::Definition && f.name.starts_with("impl"))
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(blocks, ["impl Foo", "impl<T> Bar<T>", "impl Clone for Foo"]);
}

#[test]
fn calls_are_references() {
    let (_, found) = symbols("symbols.rs", "rust");
    let calls: Vec<_> = found
        .iter()
        .filter(|f| f.role == SymbolRole::Reference && f.kind == SymbolKind::Function)
        .map(|f| f.name.as_str())
        .collect();
    // Rust's query has no calls through a path (`Point::new`).
    for name in ["scaled", "norm", "total", "square"] {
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

/// Every code point above U+00FF after a brace, as `{c` and as the
/// start of a brace range, `{1..2c`. tree-sitter-bash 0.25.1's scanner
/// reads what follows a `{` with C's `isdigit`, defined only for a
/// byte; glibc looks a code point up in a table of 384 entries, as
/// far as 2 MB past its end, and the process dies by SIGSEGV where
/// nothing is mapped there. The text is parsed in a child process,
/// this test binary run again for this test alone, so that a crash
/// fails this test and not the binary.
#[test]
fn a_code_point_after_a_brace_is_shell_text_like_any_other() {
    const CHILD: &str = "PATHLAMP_TEST_BRACE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let text: String = (0x100..=0x10_FFFF)
            .step_by(0x1000)
            .chain([0xE_0100, 0x10_FFFF])
            .filter_map(char::from_u32)
            .map(|c| format!("{{{c}\n{{1..2{c}\n"))
            .collect();
        let found = TreeSitterSource::shipped()
            .symbols("a.sh", "shell", &text)
            .unwrap();
        check_ranges(&text, &found).unwrap();
        return;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_code_point_after_a_brace_is_shell_text_like_any_other",
        ])
        .env(CHILD, "1")
        .stderr(std::process::Stdio::inherit())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", output.status);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(" 1 passed;"),
        "the child ran no test: {stdout}"
    );
}

/// Names in any script are found as written, the shell grammar's
/// scanner given no code point above U+00FF or not.
#[test]
fn shell_names_in_any_script_are_found_as_written() {
    let text = "grüße_日本() {\n    echo \"{日本}\" 😀\n}\nfunction 𝔣 { grüße_日本; }\n𝔣\n";
    let symbols = TreeSitterSource::shipped()
        .symbols("a.sh", "shell", text)
        .unwrap();
    let all: Vec<_> = symbols.iter().map(|s| (s.name.as_str(), s.role)).collect();
    use SymbolRole::{Definition, Reference};
    assert_eq!(
        all,
        [
            ("grüße_日本", Definition),
            ("echo", Reference),
            ("𝔣", Definition),
            ("grüße_日本", Reference),
            ("𝔣", Reference),
        ]
    );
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

/// React components: TSX. The TypeScript grammar reads the JSX as
/// errors, and loses the function after it.
const COMPONENT: &str = "\
export const Card = () => (
  <section>
    <h1>Title</h1>
    <p>{text}</p>
  </section>
);
export function Footer() { return <footer />; }
";

#[test]
fn a_tsx_file_is_parsed_with_the_tsx_grammar() {
    let source = TreeSitterSource::shipped();
    let expected = ["Card", "Footer"];
    let tsx = source
        .symbols("/p/App.tsx", "typescript", COMPONENT)
        .unwrap();
    assert_eq!(definitions(&tsx), expected);
    let upper = source
        .symbols("/p/App.TSX", "typescript", COMPONENT)
        .unwrap();
    assert_eq!(upper, tsx);
    let ts = source
        .symbols("/p/App.ts", "typescript", COMPONENT)
        .unwrap();
    assert_ne!(
        definitions(&ts),
        expected,
        "the TypeScript grammar does not read JSX"
    );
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

/// The text of a name as a source gives it: as written, but for a
/// label (a Rust `impl` block's), whose runs of white space are one
/// space each and which has no comments: their words are a
/// subsequence of the written text's.
fn named(text: &str, name: &str) -> bool {
    let written: Vec<&str> = text.split_whitespace().collect();
    if name == written.join(" ") {
        return true;
    }
    let mut words = written.iter().flat_map(|word| word.split("/*"));
    name.split_whitespace()
        .all(|word| words.any(|written| written.contains(word)))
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
        let written = &text[found.range.clone()];
        prop_assert!(
            written == found.name || named(written, &found.name),
            "{:?} at {:?}",
            found,
            written
        );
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
