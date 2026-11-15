//! Instruction templates: placeholders, one pass, no sanitising, the
//! shipped set and the `[send.templates.<name>]` tables.

use codeless_ext::templates::{Fill, Templates, render};
use proptest::prelude::*;

fn fill() -> Fill {
    Fill {
        selection: "fn main() {\u{1b}[31m\t}".into(),
        path: "src/main.rs".into(),
        line: 42,
        language: Some("rust".into()),
    }
}

#[test]
fn the_shipped_refactor_template_fills_selection_path_and_line() {
    let templates = Templates::shipped();
    let out = render(templates.get("refactor").unwrap(), &fill());
    assert!(
        out.text.contains("fn main() {\u{1b}[31m\t}"),
        "{:?}",
        out.text
    );
    assert!(out.text.contains("src/main.rs"));
    assert!(out.text.contains("42"));
    assert!(!out.text.contains("{selection}"));
    assert!(!out.text.contains("{path}"));
    assert!(!out.text.contains("{line}"));
    assert!(out.unknown.is_empty());
}

#[test]
fn an_unknown_placeholder_stays_and_is_listed() {
    let out = render("a {bogus} b {bogus} {path}", &fill());
    assert_eq!(out.text, "a {bogus} b {bogus} src/main.rs");
    assert_eq!(out.unknown, vec!["bogus".to_string()]);
}

#[test]
fn braces_that_are_not_placeholders_pass_through() {
    let out = render("{} { path } {{path}} {", &fill());
    assert_eq!(out.text, "{} { path } {src/main.rs} {");
    assert!(out.unknown.is_empty());
}

#[test]
fn language_is_the_models_and_empty_when_there_is_none() {
    assert_eq!(render("[{language}]", &fill()).text, "[rust]");
    let none = Fill {
        language: None,
        ..fill()
    };
    assert_eq!(render("[{language}]", &none).text, "[]");
}

#[test]
fn one_pass_what_is_put_in_is_not_scanned_again() {
    let f = Fill {
        selection: "{path} {bogus}".into(),
        path: "{selection}".into(),
        ..fill()
    };
    let out = render("{selection}|{path}", &f);
    assert_eq!(out.text, "{path} {bogus}|{selection}");
    assert!(out.unknown.is_empty());
}

#[test]
fn values_are_passed_through_unsanitised() {
    let f = Fill {
        selection: "a\u{1b}]52;c;x\u{7}b\r\n\u{0}".into(),
        path: "dir/\u{1b}[2Jname\n".into(),
        ..fill()
    };
    let out = render("{selection}\n{path}", &f);
    assert_eq!(
        out.text,
        "a\u{1b}]52;c;x\u{7}b\r\n\u{0}\ndir/\u{1b}[2Jname\n"
    );
}

#[test]
fn explain_and_fix_ship_and_render_without_configuration() {
    let templates = Templates::shipped();
    for name in ["refactor", "explain", "fix"] {
        let text = templates.get(name).expect(name);
        let out = render(text, &fill());
        assert!(out.text.contains("fn main()"), "{name}");
        assert!(out.unknown.is_empty(), "{name}");
    }
    assert!(templates.names().contains(&"explain"));
    assert_eq!(templates.get("nothing"), None);
}

#[test]
fn a_configured_template_replaces_a_shipped_one_and_a_new_name_adds() {
    let mut templates = Templates::shipped();
    let issues = templates.apply(
        "[send.templates.refactor]\ntext = \"mine {path}\"\n\n[send.templates.review]\ntext = \"review {selection}\"\n",
    );
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(templates.get("refactor"), Some("mine {path}"));
    assert_eq!(templates.get("review"), Some("review {selection}"));
    assert!(templates.get("explain").is_some());
}

#[test]
fn a_later_file_replaces_an_earlier_one() {
    let mut templates = Templates::shipped();
    templates.apply("[send.templates.fix]\ntext = \"one\"\n");
    templates.apply("[send.templates.fix]\ntext = \"two\"\n");
    assert_eq!(templates.get("fix"), Some("two"));
}

#[test]
fn a_template_without_text_or_with_a_non_string_is_an_issue_with_its_line() {
    let shipped = Templates::shipped();
    let mut templates = shipped.clone();
    let issues = templates.apply(
        "# comment\n[send.templates.fix]\nother = 1\n\n[send.templates.explain]\ntext = 5\n\n[send.templates.extra]\n",
    );
    let lines: Vec<usize> = issues.iter().map(|i| i.line).collect();
    assert_eq!(lines, vec![2, 5, 8], "{issues:?}");
    assert_eq!(templates, shipped);
}

#[test]
fn text_that_is_not_toml_or_has_no_templates_changes_nothing() {
    let shipped = Templates::shipped();
    let mut templates = shipped.clone();
    assert!(templates.apply("= = =").is_empty());
    assert!(templates.apply("[send]\nother = 1\n").is_empty());
    assert_eq!(templates, shipped);
}

proptest! {
    #[test]
    fn rendering_never_panics_and_values_occur_literally(
        template in ".*",
        selection in ".*",
        path in ".*",
        line in any::<usize>(),
        language in proptest::option::of(".*"),
    ) {
        let f = Fill { selection: selection.clone(), path: path.clone(), line, language };
        let _ = render(&template, &f);
        let out = render("<{selection}><{path}><{line}>", &f);
        prop_assert_eq!(out.text, format!("<{selection}><{path}><{line}>"));
        prop_assert!(out.unknown.is_empty());
    }

    #[test]
    fn a_template_without_placeholders_is_its_own_output(template in "[^{]*") {
        let out = render(&template, &fill());
        prop_assert_eq!(out.text, template);
        prop_assert!(out.unknown.is_empty());
    }

    #[test]
    fn one_pass_values_holding_placeholders_stay_literal(
        selection in "[a-z{} ]*",
        path in "[a-z{} ]*",
    ) {
        let f = Fill { selection: selection.clone(), path: path.clone(), ..fill() };
        let out = render("{selection}\u{0}{path}", &f);
        prop_assert_eq!(out.text, format!("{selection}\u{0}{path}"));
        prop_assert!(out.unknown.is_empty());
    }
}
