//! The manual pages and shell completions, as black boxes: the hidden
//! `--generate KIND` output, loaded by the real `bash`, `zsh` and `man`.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn codeless(args: &[&str]) -> Output {
    common::codeless()
        .args(args)
        .env_remove("CODELESS")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn generate(kind: &str) -> String {
    let output = codeless(&["--generate", kind]);
    assert!(output.status.success(), "{kind}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn have(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

/// A fresh scratch directory for one test.
fn scratch(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("pathlamp-{name}-"))
        .tempdir()
        .unwrap()
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

/// What bash's completion function offers after `codeless WORDS...`,
/// the last word being the one being completed; it is called as bash
/// calls it, with the command, that word and the one before it.
fn bash_offers(script: &Path, words: &[&str]) -> Vec<String> {
    let list: Vec<String> = words.iter().map(|w| format!("'{w}'")).collect();
    let program = format!(
        "source '{}'; COMP_WORDS=(codeless {}); COMP_CWORD={}; COMP_LINE=\"${{COMP_WORDS[*]}}\"; \
         COMP_POINT=${{#COMP_LINE}}; _codeless codeless '{cur}' '{prev}'; printf '%s\\n' \"${{COMPREPLY[@]}}\"",
        script.display(),
        list.join(" "),
        words.len(),
        cur = words.last().unwrap(),
        prev = words
            .len()
            .checked_sub(2)
            .map_or("codeless", |at| words[at]),
    );
    let output = Command::new("bash")
        .args(["--norc", "--noprofile", "-c", &program])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(String::from)
        .collect()
}

#[test]
fn the_generating_option_is_not_in_the_help() {
    let output = codeless(&["--help"]);
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("--acknowledgements"), "{help}");
    assert!(!help.contains("--generate"), "{help}");
}

#[test]
fn an_unknown_kind_is_a_usage_error() {
    let output = codeless(&["--generate", "tcsh"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[test]
fn bash_offers_the_pager_flags() {
    let tmp = scratch("bash-flags");
    let dir = tmp.path();
    let script = write(dir, "codeless.bash", &generate("bash"));
    let offered = bash_offers(&script, &["-"]);
    for flag in ["-F", "-X", "-R", "--keys"] {
        assert!(offered.iter().any(|o| o == flag), "{flag}: {offered:?}");
    }
}

#[test]
fn bash_offers_the_subcommands() {
    let tmp = scratch("bash-subcommands");
    let dir = tmp.path();
    let script = write(dir, "codeless.bash", &generate("bash"));
    let offered = bash_offers(&script, &[""]);
    for name in ["serve", "run", "ctl", "render"] {
        assert!(offered.iter().any(|o| o == name), "{name}: {offered:?}");
    }
}

#[test]
fn zsh_loads_the_completion_without_error() {
    if !have("zsh") {
        eprintln!("SKIPPED: zsh is not on PATH, so the zsh completion was not loaded");
        return;
    }
    let tmp = scratch("zsh");
    let dir = tmp.path();
    let script = write(dir, "_codeless", &generate("zsh"));
    let program = format!(
        "autoload -Uz compinit && compinit -u -d '{}/zcompdump' && source '{}' && \
         print -r -- ${{_comps[codeless]}}",
        dir.display(),
        script.display()
    );
    let output = Command::new("zsh")
        .args(["-f", "-c", &program])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "_codeless");
}

#[test]
fn fish_completes_the_command() {
    assert!(generate("fish").contains("complete -c codeless"));
}

#[test]
fn every_page_renders_with_man_and_no_warnings() {
    if !have("man") {
        eprintln!("SKIPPED: man is not on PATH");
        return;
    }
    let tmp = scratch("man");
    let dir = tmp.path();
    let mut pages = vec!["man".to_string()];
    pages.extend(
        ["run", "caps", "render", "serve", "ctl"]
            .iter()
            .map(|name| format!("man:{name}")),
    );
    for kind in pages {
        let name = format!("codeless{}.1", kind.replace("man", "").replace(':', "-"));
        let page = write(dir, &name, &generate(&kind));
        let output = Command::new("man")
            .args(["--warnings", "-l"])
            .arg(&page)
            .env("MANWIDTH", "100")
            .env("TERM", "dumb")
            .env("MANPAGER", "cat")
            .env("PAGER", "cat")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && stderr.is_empty(),
            "{kind}: {stderr}"
        );
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.contains("codeless"), "{kind}: {text}");
        if kind == "man" {
            assert!(text.contains("--no-query"), "{text}");
        }
    }
}
