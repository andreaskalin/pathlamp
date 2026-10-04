//! The keymap lint: the shipped profiles pass, and each rule reports a
//! profile that breaks it.

use codeless_keymap::{Context, LintError, Report, lint_shipped, lint_text};

fn lint(text: &str) -> Report {
    lint_text("test.toml", text).unwrap()
}

fn mentions(report: &Report, command: &str, needle: &str) -> bool {
    report
        .errors
        .iter()
        .any(|p| p.command == command && p.problem.contains(needle))
}

#[test]
fn every_shipped_profile_passes() {
    let report = lint_shipped(&[]).unwrap();
    assert!(
        report.errors.is_empty(),
        "{}",
        report
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn shipped_names_are_checked_and_unknown_ones_refused() {
    assert!(lint_shipped(&["less"]).unwrap().errors.is_empty());
    assert_eq!(
        lint_shipped(&["nano"]).unwrap_err(),
        LintError::UnknownProfile("nano".into())
    );
}

const MOVES: &str = r#"
    ["j", "view.scroll unit=line"],
    ["k", "view.scroll unit=line count=-1"],
    ["space", "view.scroll unit=page"],
    ["b", "view.scroll unit=page count=-1"],
    ["g", "view.goto target=top"],
    ["G", "view.goto target=bottom"],
    ["x", "view.goto target=line"],
"#;

#[test]
fn a_clean_profile_passes() {
    let report = lint(&format!("document = [{MOVES}]"));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}

#[test]
fn a_command_bound_only_via_ctrl_p_is_an_error() {
    let report = lint(&format!(
        "document = [{MOVES} [\"ctrl-p\", \"pane.toggle name=toc\"]]"
    ));
    let [error] = &report.errors[..] else {
        panic!("{:?}", report.errors)
    };
    assert_eq!(error.context, Context::Document);
    assert_eq!(error.command, "pane.toggle name=toc");
    assert!(error.problem.contains("ctrl-p"));
}

#[test]
fn a_command_bound_only_to_ctrl_s_is_an_error_for_the_forbidden_chord() {
    let report = lint(&format!(
        "document = [{MOVES} [\"ctrl-s\", \"search.next\"]]"
    ));
    assert!(mentions(&report, "search.next", "forbidden"));
}

#[test]
fn every_forbidden_chord_is_refused_as_the_sole_binding() {
    for chord in [
        "ctrl-/",
        "ctrl-_",
        "ctrl-7",
        "ctrl-space",
        "ctrl-@",
        "ctrl-2",
        "ctrl-shift-up",
        "shift-enter",
        "ctrl-enter",
        "ctrl-tab",
        "ctrl-s",
        "ctrl-q",
    ] {
        let report = lint(&format!(
            "document = [{MOVES} [\"{chord}\", \"search.next\"]]"
        ));
        assert!(mentions(&report, "search.next", "forbidden"), "{chord}");
    }
    // The signal chords have no bare key by nature.
    for chord in ["ctrl-c", "ctrl-\\\\"] {
        let report = lint(&format!(
            "document = [{MOVES} [\"{chord}\", \"session.close\"]]"
        ));
        assert!(!mentions(&report, "session.close", "forbidden"), "{chord}");
    }
}

#[test]
fn a_forbidden_chord_with_a_plain_alternative_is_fine() {
    let report = lint(&format!(
        "document = [{MOVES} [\"ctrl-s\", \"search.next\"], [\"n\", \"search.next\"]]"
    ));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}

#[test]
fn line_down_only_on_an_arrow_key_is_an_error() {
    let text = r#"
document = [
    ["down", "view.scroll unit=line"],
    ["k", "view.scroll unit=line count=-1"],
    ["space", "view.scroll unit=page"],
    ["b", "view.scroll unit=page count=-1"],
    ["g", "view.goto target=top"],
    ["G", "view.goto target=bottom"],
]
"#;
    let report = lint(text);
    let [error] = &report.errors[..] else {
        panic!("{:?}", report.errors)
    };
    assert_eq!(error.command, "view.scroll unit=line");
    assert!(error.problem.contains("navigation cluster"));
}

#[test]
fn top_bottom_and_goto_line_need_a_plain_key_too() {
    // `base` binds home and end, so a profile with nothing else is flagged.
    let report = lint(
        r#"document = [["j", "view.scroll unit=line"], ["k", "view.scroll unit=line count=-1"],
        ["space", "view.scroll unit=page"], ["b", "view.scroll unit=page count=-1"]]"#,
    );
    assert!(mentions(&report, "view.goto target=top", "cluster"));
    assert!(mentions(&report, "view.goto target=bottom", "cluster"));
    let report = lint(
        r#"document = [["j", "view.scroll unit=line"], ["k", "view.scroll unit=line count=-1"],
        ["space", "view.scroll unit=page"], ["b", "view.scroll unit=page count=-1"],
        ["g", "view.goto target=top"], ["G", "view.goto target=bottom"],
        ["pgup", "view.goto target=line value=50"]]"#,
    );
    assert!(mentions(
        &report,
        "view.goto target=line value=50",
        "cluster"
    ));
}

#[test]
fn ctrl_h_and_backspace_must_mean_the_same() {
    let report = lint(&format!(
        "document = [{MOVES} [\"ctrl-h\", \"nav.back\"], [\"backspace\", \"nav.forward\"]]"
    ));
    assert!(
        report
            .errors
            .iter()
            .any(|p| p.problem.contains("ctrl-h") && p.problem.contains("backspace"))
    );
    let report = lint(&format!(
        "document = [{MOVES} [\"ctrl-h\", \"nav.back\"], [\"backspace\", \"nav.back\"]]"
    ));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}

#[test]
fn ctrl_h_without_backspace_is_an_error_and_so_is_the_reverse() {
    for row in [
        "[\"ctrl-h\", \"nav.back\"]",
        "[\"backspace\", \"nav.back\"]",
    ] {
        let report = lint(&format!("document = [{MOVES} {row}]"));
        assert!(mentions(&report, "nav.back", "must mean the same"), "{row}");
    }
}

#[test]
fn ctrl_h_as_a_prefix_is_an_error() {
    let report = lint(&format!(
        "document = [{MOVES} [\"ctrl-h m\", \"pane.toggle name=help\"], [\"m\", \"pane.toggle name=help\"], [\"backspace\", \"nav.back\"]]"
    ));
    assert!(mentions(&report, "pane.toggle name=help", "reserved"));
    let report = lint(&format!(
        "document = [{MOVES} [\"ctrl-c k\", \"search.next\"], [\"n\", \"search.next\"]]"
    ));
    assert!(mentions(&report, "search.next", "reserved"));
}

#[test]
fn a_prefix_is_judged_by_its_whole_sequence() {
    let report = lint(&format!(
        "document = [{MOVES} [\"ctrl-x o\", \"pane.focus direction=next\"], [\"w\", \"pane.focus direction=next\"]]"
    ));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}

#[test]
fn a_repeated_key_in_one_context_names_the_row() {
    let report = lint(&format!(
        "document = [{MOVES} [\"n\", \"search.next\"], [\"n\", \"search.prev\"]]"
    ));
    let error = report
        .errors
        .iter()
        .find(|p| p.problem.contains("twice"))
        .expect("a duplicate");
    assert_eq!(error.context, Context::Document);
    assert!(error.problem.contains("rows 8 and 9"), "{}", error.problem);
}

#[test]
fn a_key_that_is_also_a_prefix_is_not_a_duplicate() {
    let report = lint(&format!(
        "document = [{MOVES} [\"g g\", \"view.goto target=line value=1\"]]"
    ));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}

#[test]
fn the_same_key_in_two_contexts_is_not_a_duplicate() {
    let report = lint(&format!(
        "document = [{MOVES} [\"f\", \"hints.show\"]]\ntoc = [[\"f\", \"prompt.open kind=filter\"]]"
    ));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}

#[test]
fn suspend_and_redraw_pass_through_the_command_prompt() {
    let chords = r#"["ctrl-z", "term.suspend"], ["ctrl-l", "view.redraw"]"#;
    let with = lint(&format!(
        "document = [{MOVES} [\":\", \"prompt.open kind=command\"], {chords}]"
    ));
    assert!(with.errors.is_empty(), "{:?}", with.errors);
    let without = lint(&format!("document = [{MOVES} {chords}]"));
    assert!(mentions(&without, "term.suspend", "ctrl"));
    assert!(mentions(&without, "view.redraw", "ctrl"));
}

#[test]
fn a_command_prompt_on_a_chord_does_not_excuse_suspend() {
    let report = lint(&format!(
        "document = [{MOVES} [\"alt-x\", \"prompt.open kind=command\"], [\"ctrl-z\", \"term.suspend\"]]"
    ));
    assert!(mentions(&report, "term.suspend", "ctrl"));
}

#[test]
fn a_fall_through_binding_counts_but_a_shadowed_one_does_not() {
    // `f` reaches `hints.show` in the document, so `toc` binding it on a
    // chord alone is fine; but toc shadowing `n` removes that path.
    let report = lint(&format!(
        "document = [{MOVES} [\"n\", \"search.next\"]]\ntoc = [[\"ctrl-n\", \"search.next\"]]"
    ));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let report = lint(&format!(
        "document = [{MOVES} [\"n\", \"search.next\"]]\ntoc = [[\"n\", \"search.prev\"], [\"ctrl-n\", \"search.next\"]]"
    ));
    assert!(report.errors.iter().any(|p| p.context == Context::Toc));
}

#[test]
fn zellij_intercepted_chords_are_listed_as_information() {
    let aliases = [
        "ctrl-o", "ctrl-p", "ctrl-n", "ctrl-b", "ctrl-g", "ctrl-h", "ctrl-s", "ctrl-q", "ctrl-t",
    ];
    let rows: String = aliases
        .iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "[\"{c}\", \"x.c{i}\"], [\"{}\", \"x.c{i}\"],",
                (b'0' + i as u8) as char
            )
        })
        .collect();
    let report = lint(&format!(
        "document = [{MOVES} {rows} [\"backspace\", \"x.c5\"]]"
    ));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    for chord in aliases {
        assert!(
            report
                .info
                .iter()
                .any(|p| p.problem.contains(&format!("`{chord}`"))),
            "{chord}: {:?}",
            report.info
        );
    }
}

#[test]
fn information_does_not_fail_the_lint() {
    let report = lint_shipped(&[]).unwrap();
    assert!(!report.info.is_empty());
    assert!(report.errors.is_empty());
}

#[test]
fn a_file_that_does_not_load_is_a_load_error() {
    assert!(lint_text("bad.toml", "document = [[\"j\"]]").is_err());
}
