//! Open-with rules, the pure part: the `[open_with.<ext>]` tables.

use pathlamp_ext::open_with::parse;
use pathlamp_ext::{Mode, merge};

#[test]
fn a_rule_is_named_by_its_extension_and_runs_async_by_default() {
    let parsed = parse("[open_with.pdf]\nrun = \"zathura\"\n");
    assert_eq!(parsed.issues, []);
    assert_eq!(parsed.commands.len(), 1);
    let rule = &parsed.commands[0];
    assert_eq!(rule.name, "pdf");
    assert_eq!(rule.run, "zathura");
    assert_eq!(rule.mode, Mode::Async);
    assert_eq!(rule.stdin, None);
}

#[test]
fn a_bad_key_is_an_issue_with_its_line_and_the_other_rules_hold() {
    let parsed = parse(
        "[open_with.PDF]\nrun = \"a\"\n\n\
         [open_with.\".pdf\"]\nrun = \"b\"\n\n\
         [open_with.pdf]\n\n\
         [open_with.png]\nrun = \"feh\"\n",
    );
    let names: Vec<&str> = parsed.commands.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["png"]);
    let lines: Vec<usize> = parsed.issues.iter().map(|i| i.line).collect();
    assert_eq!(lines, [1, 4, 7], "{:?}", parsed.issues);
    assert!(parsed.issues[0].message.contains("lower case"));
    assert!(parsed.issues[2].message.contains("no `run`"));
}

#[test]
fn a_bad_mode_is_the_issue_a_declaration_gives() {
    let parsed = parse("[open_with.pdf]\nrun = \"zathura\"\nmode = \"sideways\"\n");
    assert!(parsed.commands.is_empty());
    assert_eq!(parsed.issues.len(), 1);
    assert_eq!(parsed.issues[0].line, 3);
    assert!(
        parsed.issues[0].message.contains("open_with.pdf.mode"),
        "{}",
        parsed.issues[0].message
    );
}

#[test]
fn the_other_fields_of_a_declaration_are_read() {
    let parsed =
        parse("[open_with.html]\nrun = \"open -W\"\nmode = \"foreground\"\nstdin = \"none\"\n");
    assert_eq!(parsed.issues, []);
    assert_eq!(parsed.commands[0].mode, Mode::Foreground);
}

#[test]
fn a_later_layer_replaces_an_earlier_rule_of_the_same_extension() {
    let base = parse("[open_with.pdf]\nrun = \"old\"\n[open_with.png]\nrun = \"feh\"\n");
    let user = parse("[open_with.pdf]\nrun = \"new\"\n");
    let merged = merge([base.commands, user.commands]);
    let rules: Vec<(&str, &str)> = merged
        .iter()
        .map(|d| (d.name.as_str(), d.run.as_str()))
        .collect();
    assert_eq!(rules, [("pdf", "new"), ("png", "feh")]);
}

#[test]
fn an_unknown_field_of_a_rule_is_an_issue_with_its_line_and_a_hint_when_close() {
    let parsed = parse("[open_with.pdf]\nrun = \"zathura\"\nmod = \"async\"\nshell = true\n");
    let found: Vec<(usize, &str)> = parsed
        .issues
        .iter()
        .map(|i| (i.line, i.message.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (
                3,
                "no field `mod` in `open_with.pdf`; did you mean `mode`? \
                 (the fields are run, mode, stdin, stdout, timeout)"
            ),
            (
                4,
                "no field `shell` in `open_with.pdf` \
                 (the fields are run, mode, stdin, stdout, timeout)"
            ),
        ]
    );
    assert_eq!(parsed.commands.len(), 1);
}
