//! `codeless --acknowledgements`, as a black box: what the binary
//! prints about the licences of everything it bundles.

use std::process::{Command, Output, Stdio};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(args)
        .env_remove("CODELESS")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn acknowledgements() -> String {
    let output = run(&["--acknowledgements"]);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn root_file(name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(name)).unwrap()
}

#[test]
fn prints_to_a_pipe_with_no_file_argument_and_exits_zero() {
    let text = acknowledgements();
    assert!(!text.trim().is_empty());
}

#[test]
fn help_lists_the_flag() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("--acknowledgements"), "{stdout}");
}

#[test]
fn starts_with_codelesss_own_licence() {
    let text = acknowledgements();
    assert!(
        text.starts_with(root_file("LICENSE").trim_end()),
        "{}",
        &text[..text.len().min(200)]
    );
}

#[test]
fn includes_comraks_bsd_notice() {
    let text = acknowledgements();
    assert!(text.contains("Comrak contributors"));
    assert!(text.contains("Redistributions of source code must retain"));
}

#[test]
fn includes_every_syntax_definition_licence() {
    let text = acknowledgements();
    let syntaxes = codeless_highlight::syntax_acknowledgements();
    assert!(!syntaxes.is_empty());
    assert!(text.contains(&syntaxes));
}

#[test]
fn includes_the_markless_notice_for_every_ported_function() {
    let text = acknowledgements();
    assert!(text.contains("Josh V"));
    let third_party = root_file("THIRD-PARTY.md");
    let ported = third_party.split("## Ported code").nth(1).unwrap();
    let mut functions = 0;
    for line in ported.lines().filter(|l| l.starts_with("* `")) {
        for name in line
            .split('`')
            .skip(1)
            .step_by(2)
            .take_while(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_'))
        {
            functions += 1;
            assert!(text.contains(name), "{name} is missing");
        }
    }
    assert!(functions >= 5, "{functions}");
}

#[test]
fn does_not_name_the_registry_path_of_this_machine() {
    let text = acknowledgements();
    assert!(!text.contains(".cargo/registry"));
}
