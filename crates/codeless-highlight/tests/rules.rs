//! The rule-file format: what parses, and that a mistake is reported
//! with the file and the line it is on.

use codeless_highlight::{
    RuleError, RuleErrorKind, Rules, resolve_language, shipped_rule_files, shipped_rules,
};

/// The example the format is documented by.
const EXAMPLE: &str = r#"# rules/rust.toml: what a definition and a reference look like in
# the scopes of the Rust syntax.
[[definition]]
scope = "entity.name.function"
kind = "function"

[[definition]]
scope = "entity.name.struct"
kind = "class"

[[definition]]
scope = "entity.name.type"
kind = "type"
within = ["meta.type"]          # only with one of these on the stack

[[reference]]
scope = "variable.function"
kind = "function"

[[reference]]
scope = "source.rust"          # on every stretch: needs a neighbour
kind = "function"
after = ["::"]                 # the nearest stretch before, not blank
before = ["(", "::<"]          # the nearest stretch after, not blank

[ignore]
scopes = ["meta.use"]           # nothing under these is a symbol
names = []                      # names that are never symbols
"#;

fn error(text: &str) -> RuleError {
    Rules::parse("rules/x.toml", text).expect_err("the file must not parse")
}

#[test]
fn the_documented_example_parses() {
    assert!(Rules::parse("rules/rust.toml", EXAMPLE).is_ok());
}

#[test]
fn an_empty_file_parses_to_no_rules() {
    assert!(Rules::parse("rules/x.toml", "").is_ok());
}

#[test]
fn an_unknown_kind_is_an_error_naming_the_line() {
    let e = error("[[definition]]\nscope = \"entity.name.struct\"\nkind = \"struct\"\n");
    assert_eq!(e.kind, RuleErrorKind::UnknownKind("struct".into()));
    assert_eq!((e.file.as_str(), e.line), ("rules/x.toml", 3));
    assert_eq!(e.to_string(), "rules/x.toml, line 3: unknown kind `struct`");
}

#[test]
fn a_scope_that_does_not_parse_is_an_error_naming_the_line() {
    let e = error("[[reference]]\nkind = \"function\"\n\nscope = \"variable function\"\n");
    assert_eq!(e.kind, RuleErrorKind::BadScope("variable function".into()));
    assert_eq!(e.line, 4);
    let e = error(
        "[[definition]]\nscope = \"entity.name\"\nkind = \"type\"\nwithin = [\n  \"meta.type\",\n  \"meta..x\",\n]\n",
    );
    assert_eq!(e.kind, RuleErrorKind::BadScope("meta..x".into()));
    assert_eq!(e.line, 6);
    let e = error("[ignore]\nscopes = [\"\"]\n");
    assert_eq!(e.kind, RuleErrorKind::BadScope(String::new()));
    assert_eq!(e.line, 2);
    let e = error("[ignore]\nscopes = [\"a.b.c.d.e.f.g.h.i\"]\n");
    assert_eq!(e.kind, RuleErrorKind::BadScope("a.b.c.d.e.f.g.h.i".into()));
}

#[test]
fn a_rule_on_a_base_scope_without_after_or_before_is_an_error_naming_the_line() {
    let rule = |scope: &str, keys: &str| {
        format!(
            "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n\n[[reference]]\nscope = \"{scope}\"\nkind = \"function\"\n{keys}"
        )
    };
    for scope in [
        "source.rust",
        "source",
        "text.html.markdown",
        "source.rust.x",
    ] {
        let e = error(&rule(scope, ""));
        assert_eq!(e.kind, RuleErrorKind::BaseScope(scope.into()), "{scope}");
        assert_eq!(e.line, 5, "{scope}");
        let e = error(&rule(scope, "within = [\"meta.block\"]\n"));
        assert_eq!(e.kind, RuleErrorKind::BaseScope(scope.into()), "{scope}");
        for keys in ["after = [\"::\"]\n", "before = [\"(\"]\n"] {
            assert!(Rules::parse("rules/x.toml", &rule(scope, keys)).is_ok());
        }
    }
    assert!(Rules::parse("rules/x.toml", &rule("meta.block", "")).is_ok());
    let e = error(&rule("source.rust", ""));
    assert_eq!(
        e.to_string(),
        "rules/x.toml, line 5: `source.rust` is on every stretch: the rule needs `after` or `before`"
    );
}

#[test]
fn after_and_before_are_non_empty_arrays_of_strings() {
    let rule = |keys: &str| {
        format!("[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n{keys}")
    };
    for key in ["after", "before"] {
        let e = error(&rule(&format!("{key} = \"fn\"\n")));
        assert_eq!(e.kind, RuleErrorKind::BadValue("an array of strings"));
        assert_eq!(e.line, 4);
        let e = error(&rule(&format!("{key} = [3]\n")));
        assert_eq!(e.kind, RuleErrorKind::BadValue("an array of strings"));
        let e = error(&rule(&format!("{key} = []\n")));
        assert_eq!(
            e.kind,
            RuleErrorKind::BadValue("a non-empty array of strings")
        );
        assert_eq!(e.line, 4);
    }
}

#[test]
fn an_unknown_key_is_an_error_naming_the_line() {
    let e = error(
        "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\nwhitin = []\n",
    );
    assert_eq!(e.kind, RuleErrorKind::UnknownKey("whitin".into()));
    assert_eq!(e.line, 4);
    assert_eq!(e.to_string(), "rules/x.toml, line 4: unknown key `whitin`");
    let e = error(
        "# a comment\n\n[[definitions]]\nscope = \"entity.name.function\"\nkind = \"function\"\n",
    );
    assert_eq!(e.kind, RuleErrorKind::UnknownKey("definitions".into()));
    assert_eq!(e.line, 3);
    let e = error("[ignore]\nscopes = []\nname = []\n");
    assert_eq!(e.kind, RuleErrorKind::UnknownKey("name".into()));
    assert_eq!(e.line, 3);
}

#[test]
fn a_rule_without_scope_or_kind_is_an_error_naming_its_table() {
    let e = error(
        "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n\n[[definition]]\nkind = \"function\"\n",
    );
    assert_eq!(e.kind, RuleErrorKind::MissingKey("scope"));
    assert_eq!(e.line, 5);
    let e = error("[[reference]]\nscope = \"variable.function\"\n");
    assert_eq!(e.kind, RuleErrorKind::MissingKey("kind"));
    assert_eq!(e.line, 1);
}

#[test]
fn a_value_of_the_wrong_type_is_an_error_naming_the_line() {
    let e = error("[[definition]]\nscope = \"entity.name.function\"\nkind = 3\n");
    assert_eq!(e.kind, RuleErrorKind::BadValue("a string"));
    assert_eq!(e.line, 3);
    let e = error("[ignore]\nnames = \"if\"\n");
    assert_eq!(e.kind, RuleErrorKind::BadValue("an array of strings"));
    assert_eq!(e.line, 2);
    let e = error("definition = 1\n");
    assert_eq!(e.kind, RuleErrorKind::BadValue("an array of tables"));
    assert_eq!(e.line, 1);
}

#[test]
fn invalid_toml_is_an_error_naming_the_line() {
    let e = error("[[definition]]\nscope = \n");
    assert!(matches!(e.kind, RuleErrorKind::Syntax(_)), "{e:?}");
    assert_eq!(e.line, 2);
}

#[test]
fn every_shipped_rule_file_parses_and_is_named_after_its_language() {
    let languages: Vec<&str> = shipped_rule_files().iter().map(|(id, _)| *id).collect();
    assert_eq!(
        languages,
        [
            "rust",
            "python",
            "typescript",
            "javascript",
            "go",
            "c",
            "cpp",
            "java",
            "csharp",
            "julia",
            "shell",
            "toml",
            "awk",
        ]
    );
    for (language, text) in shipped_rule_files() {
        let file = format!("rules/{language}.toml");
        if let Err(e) = Rules::parse(&file, text) {
            panic!("{e}");
        }
        let id = resolve_language(language).unwrap_or_else(|| panic!("{file}: no such language"));
        assert_eq!(id.as_str(), *language);
    }
    let parsed: Vec<&str> = shipped_rules().iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(parsed, languages);
}

#[test]
fn an_array_with_an_entry_that_is_no_string_is_an_error_naming_the_line() {
    let e = error("[ignore]\nscopes = []\nnames = [\"if\", 3]\n");
    assert_eq!(e.kind, RuleErrorKind::BadValue("an array of strings"));
    assert_eq!(e.line, 3);
}
