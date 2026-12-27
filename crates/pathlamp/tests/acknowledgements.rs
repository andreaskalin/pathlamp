//! `pathlamp --acknowledgements`, as a black box: what the binary
//! prints about the licences of everything it bundles.

mod common;

use std::process::{Output, Stdio};

fn run(args: &[&str]) -> Output {
    common::pathlamp()
        .args(args)
        .env_remove("PATHLAMP")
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
fn starts_with_pathlamps_own_licence() {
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
    let syntaxes = pathlamp_highlight::syntax_acknowledgements();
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

/// The words of `text`: how its lines are broken does not matter.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The font within mathra is in every copy of the program, so its copyright
/// notice and its whole licence are too (P120). `tests/licences` has the file
/// as mathra's package has it, in `fonts/`.
#[test]
fn includes_the_notice_and_the_whole_licence_of_the_stix_font() {
    let text = words(&acknowledgements());
    let file = include_str!("licences/OFL-STIXTwoMath.txt");
    let notice = file.lines().next().unwrap();
    assert!(
        notice.contains("The STIX Fonts Project Authors"),
        "{notice}"
    );
    assert!(
        notice.contains("Reserved Font Name \"TM Math\""),
        "{notice}"
    );
    assert!(text.contains(&words(notice)), "no: {notice}");
    let start = file.find("SIL OPEN FONT LICENSE Version 1.1").unwrap();
    let licence = words(&file[start..]);
    assert!(licence.ends_with("OTHER DEALINGS IN THE FONT SOFTWARE."));
    assert!(text.contains(&licence), "the OFL is not there whole");
}

/// mathra's package has no licence text: this is `LICENSE-MIT` of its
/// repository, at the commit the package was made from.
#[test]
fn includes_mathras_licence_with_its_copyright_line() {
    let text = words(&acknowledgements());
    let licence = include_str!("licences/mathra-LICENSE-MIT.txt");
    assert!(licence.contains("Copyright (c) 2026 Matheus Mota"));
    assert!(text.contains(&words(licence)), "not there whole: {licence}");
}
