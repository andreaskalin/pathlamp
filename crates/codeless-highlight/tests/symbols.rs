//! Symbols from scopes: the definitions and references the shipped rule
//! files find in the fixtures of `fixtures/code/`, and what a rule file
//! means.

use codeless_highlight::{
    Highlighter, Rules, SymbolKind, SymbolRole, SymbolSpan, SyntectHighlighter, resolve_language,
    shipped_rules,
};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/code/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn symbols_with(highlighter: &SyntectHighlighter, language: &str, text: &str) -> Vec<SymbolSpan> {
    let language =
        resolve_language(language).unwrap_or_else(|| panic!("{language} resolves to no language"));
    highlighter.highlight(language, text, None).symbols
}

/// The symbols the shipped rules find.
fn symbols(language: &str, text: &str) -> Vec<SymbolSpan> {
    let highlighter = SyntectHighlighter::new().with_rules(shipped_rules());
    symbols_with(&highlighter, language, text)
}

/// The symbols of Rust `text` under the rule file `rules`.
fn rust_symbols(rules: &str, text: &str) -> Vec<SymbolSpan> {
    let rules = Rules::parse("rules/rust.toml", rules).unwrap();
    let rust = resolve_language("rust").unwrap();
    let highlighter = SyntectHighlighter::new().with_rules(vec![(rust, rules)]);
    symbols_with(&highlighter, "rust", text)
}

fn with_role(symbols: &[SymbolSpan], role: SymbolRole) -> Vec<(SymbolKind, String)> {
    symbols
        .iter()
        .filter(|s| s.role == role)
        .map(|s| (s.kind, s.name.clone()))
        .collect()
}

/// The `kind name` lines a fixture's comment header lists under
/// `title`, up to the first comment line that is not one.
fn listed(text: &str, title: &str) -> Vec<(SymbolKind, String)> {
    text.lines()
        .map_while(|line| {
            let comment = line.strip_prefix("//").or_else(|| line.strip_prefix('#'))?;
            Some(comment.trim())
        })
        .skip_while(|line| *line != title)
        .skip(1)
        .map_while(|line| {
            let (kind, name) = line.split_once(' ')?;
            Some((SymbolKind::from_name(kind)?, name.to_string()))
        })
        .collect()
}

fn names(list: &[(SymbolKind, &str)]) -> Vec<(SymbolKind, String)> {
    list.iter().map(|(k, n)| (*k, n.to_string())).collect()
}

#[test]
fn the_rust_fixture_yields_its_definitions_in_source_order() {
    use SymbolKind::{Class, Constant, Function, Interface, Macro, Module};
    let text = fixture("symbols.rs");
    let symbols = symbols("rust", &text);
    // What comes before each name in the source: the range starts at
    // the first byte of the name.
    let expected = [
        (Module, "geometry", "mod "),
        (Constant, "UNIT", "pub const "),
        (Class, "Point", "struct "),
        (Class, "Shape", "enum "),
        (Interface, "Area", "trait "),
        (Function, "area", "    fn "),
        (Function, "new", "    fn "),
        (Function, "norm", "    fn "),
        (Macro, "square", "macro_rules! "),
        (Function, "scaled", "\nfn "),
        (Function, "total", "\nfn "),
        (Function, "main", "\nfn "),
    ];
    let definitions: Vec<&SymbolSpan> = symbols
        .iter()
        .filter(|s| s.role == SymbolRole::Definition)
        .collect();
    assert_eq!(
        with_role(&symbols, SymbolRole::Definition),
        names(&expected.map(|(kind, name, _)| (kind, name)))
    );
    for (symbol, (_, name, before)) in definitions.iter().zip(expected) {
        assert_eq!(&text[symbol.range.clone()], name);
        assert!(text[..symbol.range.start].ends_with(before), "{symbol:?}");
    }
    assert_eq!(
        with_role(&symbols, SymbolRole::Definition),
        listed(&text, "Definitions:")
    );
}

#[test]
fn the_rust_fixtures_call_sites_are_function_references() {
    use SymbolKind::Function;
    let text = fixture("symbols.rs");
    let symbols = symbols("rust", &text);
    let references = with_role(&symbols, SymbolRole::Reference);
    assert_eq!(
        references,
        names(&[
            (Function, "scaled"),
            (Function, "norm"),
            (Function, "new"),
            (Function, "total"),
            (Function, "scaled"),
            (Function, "total"),
        ])
    );
    assert_eq!(references, listed(&text, "References:"));
    for symbol in symbols.iter().filter(|s| s.role == SymbolRole::Reference) {
        assert_eq!(text[symbol.range.clone()], symbol.name);
        assert!(text[symbol.range.end..].starts_with('('), "{symbol:?}");
    }
}

const RUST: &str = "\
trait Area {
    fn area(&self) -> f64;
}

impl Point {
    fn norm(&self) -> f64 {
        scaled(self.x)
    }
}

fn scaled(value: f64) -> f64 {
    value
}
";

const FUNCTIONS: &str = "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n";

fn named(symbols: &[SymbolSpan]) -> Vec<&str> {
    symbols.iter().map(|s| s.name.as_str()).collect()
}

#[test]
fn a_rule_selects_the_stretches_its_scope_is_a_prefix_of() {
    let symbols = rust_symbols(FUNCTIONS, RUST);
    assert_eq!(named(&symbols), ["area", "norm", "scaled"]);
    assert!(symbols.iter().all(|s| s.kind == SymbolKind::Function));
    assert!(symbols.iter().all(|s| s.role == SymbolRole::Definition));
    assert_eq!(
        symbols[2].range,
        RUST.rfind("scaled").unwrap()..RUST.rfind("scaled").unwrap() + 6
    );
}

#[test]
fn an_ignored_name_is_never_a_symbol() {
    let rules = format!("{FUNCTIONS}\n[ignore]\nnames = [\"norm\"]\n");
    assert_eq!(named(&rust_symbols(&rules, RUST)), ["area", "scaled"]);
}

#[test]
fn nothing_under_an_ignored_scope_is_a_symbol() {
    let rules = format!("{FUNCTIONS}\n[ignore]\nscopes = [\"meta.impl\", \"meta.zzz\"]\n");
    assert_eq!(named(&rust_symbols(&rules, RUST)), ["area", "scaled"]);
}

#[test]
fn a_rule_with_within_needs_one_of_its_scopes_on_the_stack() {
    let rules = "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\nwithin = [\"meta.zzz\", \"meta.trait\"]\n";
    assert_eq!(named(&rust_symbols(rules, RUST)), ["area"]);
}

#[test]
fn among_the_rules_of_a_scope_the_first_in_the_file_that_holds_wins() {
    let method = "[[reference]]\nscope = \"entity.name.function\"\nkind = \"method\"\nwithin = [\"meta.impl\"]\n";
    let kinds = |rules: &str| -> Vec<(SymbolKind, SymbolRole)> {
        rust_symbols(rules, RUST)
            .iter()
            .map(|s| (s.kind, s.role))
            .collect()
    };
    let function = (SymbolKind::Function, SymbolRole::Definition);
    assert_eq!(
        kinds(&format!("{method}\n{FUNCTIONS}")),
        [
            function,
            (SymbolKind::Method, SymbolRole::Reference),
            function
        ]
    );
    assert_eq!(
        kinds(&format!("{FUNCTIONS}\n{method}")),
        [function, function, function]
    );
}

#[test]
fn the_innermost_scope_with_a_rule_selects_whatever_the_file_order() {
    let rules =
        format!("[[definition]]\nscope = \"meta.function\"\nkind = \"module\"\n\n{FUNCTIONS}");
    let symbols = rust_symbols(&rules, RUST);
    let scaled: Vec<&SymbolSpan> = symbols.iter().filter(|s| s.name == "scaled").collect();
    assert_eq!(scaled.len(), 1, "{symbols:?}");
    assert_eq!(scaled[0].kind, SymbolKind::Function);
}

#[test]
fn a_scope_whose_rules_do_not_hold_does_not_fall_through_to_an_outer_scope() {
    let rules = "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\nwithin = [\"meta.trait\"]\n\n[[definition]]\nscope = \"meta.function\"\nkind = \"module\"\n";
    let symbols = rust_symbols(rules, RUST);
    assert!(
        symbols
            .iter()
            .any(|s| s.name == "area" && s.kind == SymbolKind::Function)
    );
    assert!(
        !symbols
            .iter()
            .any(|s| s.name == "scaled" || s.name == "norm"),
        "{symbols:?}"
    );
}

#[test]
fn a_highlighter_without_rules_for_the_language_finds_no_symbols() {
    assert!(symbols_with(&SyntectHighlighter::new(), "rust", RUST).is_empty());
    let python = resolve_language("python").unwrap();
    let rules = Rules::parse("rules/python.toml", FUNCTIONS).unwrap();
    let highlighter = SyntectHighlighter::new().with_rules(vec![(python, rules)]);
    assert!(symbols_with(&highlighter, "rust", RUST).is_empty());
    assert!(
        highlighter
            .highlight_info("no-such-language", RUST, None)
            .symbols
            .is_empty()
    );
}

/// The definitions the shipped rules find in fixture `file`, which must
/// be the ones its comment header lists, and at least one.
fn fixture_definitions(language: &str, file: &str) -> Vec<(SymbolKind, String)> {
    let text = fixture(file);
    let symbols = symbols(language, &text);
    let definitions = with_role(&symbols, SymbolRole::Definition);
    assert_eq!(definitions, listed(&text, "Definitions:"), "{file}");
    assert!(!definitions.is_empty(), "{file} lists no definitions");
    for symbol in &symbols {
        assert_eq!(text[symbol.range.clone()], symbol.name, "{file}");
    }
    definitions
}

#[test]
fn the_python_fixture_yields_a_function_a_class_and_its_two_methods() {
    use SymbolKind::{Class, Function};
    assert_eq!(
        fixture_definitions("python", "symbols.py"),
        names(&[
            (Function, "greet"),
            (Class, "Counter"),
            (Function, "__init__"),
            (Function, "bump"),
        ])
    );
}

#[test]
fn the_typescript_fixture_yields_four_definitions_and_none_for_an_annotation() {
    use SymbolKind::{Class, Function, Interface, Type};
    let text = fixture("symbols.ts");
    let code = text.lines().filter(|line| !line.starts_with("//"));
    assert_eq!(
        code.map(|line| line.matches(": ").count()).sum::<usize>(),
        10,
        "ten type annotations"
    );
    assert_eq!(
        fixture_definitions("typescript", "symbols.ts"),
        names(&[
            (Interface, "Shape"),
            (Class, "Circle"),
            (Type, "Pair"),
            (Function, "describe"),
        ])
    );
}

#[test]
fn the_javascript_fixture_yields_the_definitions_its_header_lists() {
    let definitions = fixture_definitions("javascript", "symbols.js");
    assert_eq!(definitions.len(), 5);
    assert!(definitions.contains(&(SymbolKind::Function, "report".into())));
}

#[test]
fn the_go_fixture_yields_the_definitions_its_header_lists() {
    let definitions = fixture_definitions("go", "symbols.go");
    assert_eq!(definitions.len(), 8);
    assert_eq!(definitions[0], (SymbolKind::Constant, "Unit".into()));
}

#[test]
fn a_use_of_a_constant_is_no_definition_in_go_and_julia() {
    for (language, file, name) in [
        ("go", "symbols.go", "Unit"),
        ("julia", "symbols.jl", "UNIT"),
    ] {
        let text = fixture(file);
        let symbols = symbols(language, &text);
        let of_name = |role| {
            symbols
                .iter()
                .filter(|s| s.name == name && s.role == role)
                .count()
        };
        assert_eq!(of_name(SymbolRole::Definition), 1, "{file}");
        assert!(text.matches(name).count() > 2, "{file} uses {name}");
    }
}

#[test]
fn the_c_fixture_yields_the_definitions_its_header_lists() {
    let definitions = fixture_definitions("c", "symbols.c");
    assert_eq!(definitions.len(), 9);
    assert_eq!(definitions[1], (SymbolKind::Macro, "SQUARE".into()));
    assert_eq!(definitions[3], (SymbolKind::Type, "point_t".into()));
}

#[test]
fn the_cpp_fixtures_define_is_a_macro_and_its_class_a_class() {
    let definitions = fixture_definitions("cpp", "symbols.cpp");
    assert_eq!(definitions.len(), 8);
    assert_eq!(definitions[0], (SymbolKind::Macro, "LIMIT".into()));
    assert_eq!(definitions[1], (SymbolKind::Module, "geometry".into()));
    assert_eq!(definitions[2], (SymbolKind::Class, "Point".into()));
}

#[test]
fn the_java_fixture_yields_the_definitions_its_header_lists() {
    let definitions = fixture_definitions("java", "symbols.java");
    assert_eq!(definitions.len(), 11);
    assert_eq!(definitions[0], (SymbolKind::Module, "shapes".into()));
    assert_eq!(definitions[6], (SymbolKind::Constant, "UNIT".into()));
}

#[test]
fn a_dotted_java_package_is_one_module() {
    let symbols = symbols("java", "package org.example.shapes;\n\nclass A {}\n");
    assert_eq!(
        with_role(&symbols, SymbolRole::Definition),
        names(&[
            (SymbolKind::Module, "org.example.shapes"),
            (SymbolKind::Class, "A")
        ])
    );
    assert_eq!(symbols[0].range, 8..26);
}

#[test]
fn the_csharp_fixture_yields_the_definitions_its_header_lists() {
    let definitions = fixture_definitions("csharp", "symbols.cs");
    assert_eq!(definitions.len(), 8);
    assert_eq!(definitions[1], (SymbolKind::Interface, "IArea".into()));
}

#[test]
fn the_julia_fixture_yields_the_definitions_its_header_lists() {
    let definitions = fixture_definitions("julia", "symbols.jl");
    assert_eq!(definitions.len(), 5);
    assert_eq!(definitions[0], (SymbolKind::Constant, "UNIT".into()));
    assert_eq!(definitions[4], (SymbolKind::Macro, "twice".into()));
}

#[test]
fn the_shell_fixture_yields_the_definitions_its_header_lists() {
    let definitions = fixture_definitions("shell", "symbols.sh");
    assert_eq!(
        definitions,
        names(&[
            (SymbolKind::Function, "greet"),
            (SymbolKind::Function, "cleanup"),
            (SymbolKind::Function, "main"),
        ])
    );
}

#[test]
fn the_toml_fixtures_tables_are_sections_a_dotted_one_whole() {
    let definitions = fixture_definitions("toml", "symbols.toml");
    assert_eq!(
        definitions,
        names(&[
            (SymbolKind::Section, "package"),
            (SymbolKind::Section, "dependencies"),
            (SymbolKind::Section, "profile.release"),
            (SymbolKind::Section, "bin"),
        ])
    );
}

/// A rule on line comments, with the `//` kept out of the name.
const COMMENTS: &str = "[[definition]]\nscope = \"comment.line\"\nkind = \"section\"\n\n[ignore]\nscopes = [\"punctuation.definition.comment\"]\n";

#[test]
fn a_name_is_trimmed_and_its_range_starts_at_its_first_character() {
    let text = "//  padded\nfn f() {}\n";
    let symbols = rust_symbols(COMMENTS, text);
    assert_eq!(named(&symbols), ["padded"]);
    assert_eq!(symbols[0].range, 4..10);
}

#[test]
fn a_stretch_of_several_words_or_of_none_is_no_name() {
    let symbols = rust_symbols(COMMENTS, "// two words\n//\n//   \n// one\n");
    assert_eq!(named(&symbols), ["one"]);
}

#[test]
fn a_constant_is_told_from_its_use_by_the_word_before_it() {
    let text = "const MAX: u32 = 1;\nstatic NAMES: u32 = 2;\nfn f() -> u32 { MAX + NAMES }\n";
    let symbols = symbols("rust", text);
    assert_eq!(
        with_role(&symbols, SymbolRole::Definition),
        names(&[
            (SymbolKind::Constant, "MAX"),
            (SymbolKind::Constant, "NAMES"),
            (SymbolKind::Function, "f"),
        ])
    );
    assert!(with_role(&symbols, SymbolRole::Reference).is_empty());
}

#[test]
fn a_call_through_a_path_is_a_reference_to_its_last_segment() {
    let text = "fn f() {\n    let a = std::cmp::max(1, 2);\n    let b = Vec::<u8>::new();\n    let c = a::b;\n    let d = Point::new (1);\n}\n";
    let references = with_role(&symbols("rust", text), SymbolRole::Reference);
    assert_eq!(
        references,
        names(&[
            (SymbolKind::Function, "max"),
            (SymbolKind::Function, "new"),
            (SymbolKind::Function, "new"),
        ])
    );
}

const AFTER_FN: &str =
    "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\nafter = [\"fn\"]\n";

#[test]
fn after_holds_for_the_nearest_stretch_before_that_is_not_white_space() {
    let text = "fn a() {}\n  fn   b() {}\npub fn c() {}\n";
    assert_eq!(named(&rust_symbols(AFTER_FN, text)), ["a", "b", "c"]);
    let after_pub = AFTER_FN.replace("\"fn\"", "\"pub\"");
    assert!(rust_symbols(&after_pub, text).is_empty());
}

#[test]
fn after_fails_for_a_name_first_on_its_line() {
    let text = "fn\na() {}\nfn b() {}\n";
    assert_eq!(named(&rust_symbols(AFTER_FN, text)), ["b"]);
}

const BEFORE_PAREN: &str =
    "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\nbefore = [\"(\"]\n";

#[test]
fn before_holds_for_the_nearest_stretch_after_that_is_not_white_space() {
    let text = "fn a(x: u8) {}\nfn b  (x: u8) {}\nfn c<T>(x: T) {}\n";
    assert_eq!(named(&rust_symbols(BEFORE_PAREN, text)), ["a", "b"]);
}

#[test]
fn before_fails_for_a_name_last_on_its_line() {
    let text = "fn a\n(x: u8) {}\nfn b(x: u8) {}\n";
    assert_eq!(named(&rust_symbols(BEFORE_PAREN, text)), ["b"]);
}

#[test]
fn a_rule_with_both_keys_needs_both_to_hold() {
    let rules = "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\nafter = [\"fn\"]\nbefore = [\"<\"]\n";
    let text = "fn a(x: u8) {}\nfn b<T>(x: T) {}\n";
    assert_eq!(named(&rust_symbols(rules, text)), ["b"]);
}

#[test]
fn the_first_rule_whose_neighbours_hold_is_selected() {
    let rules = "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\nbefore = [\"<\"]\n\n[[definition]]\nscope = \"entity.name.function\"\nkind = \"method\"\n";
    let kinds: Vec<SymbolKind> = rust_symbols(rules, "fn a<T>() {}\nfn b() {}\n")
        .iter()
        .map(|s| s.kind)
        .collect();
    assert_eq!(kinds, [SymbolKind::Function, SymbolKind::Method]);
}
