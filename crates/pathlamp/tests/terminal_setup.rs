//! The terminal set-up guide (`docs/terminal-setup.md`) keeps the promises
//! the smoke tests and the reader rely on: the two configuration blocks
//! exist, the tmux block turns `set-clipboard` on, the zellij block does
//! not set `copy_command`, and each section says what the research
//! behind it says.

use std::fs;
use std::path::PathBuf;

fn guide() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/terminal-setup.md");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The fenced block that follows the line `marker`, without its fences.
fn block(text: &str, marker: &str) -> String {
    let mut lines = text.lines().skip_while(|l| l.trim() != marker).skip(1);
    let fence = lines
        .find(|l| !l.trim().is_empty())
        .unwrap_or_else(|| panic!("nothing after {marker}"));
    assert!(
        fence.starts_with("```"),
        "{marker} is not followed by a block"
    );
    lines
        .take_while(|l| !l.starts_with("```"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text of the section whose heading line is `heading`, up to the
/// next heading of the same level.
fn section(text: &str, heading: &str) -> String {
    let level = heading.chars().take_while(|c| *c == '#').count();
    let mut in_fence = false;
    let mut out = Vec::new();
    let mut found = false;
    for line in text.lines() {
        if line.starts_with("```") {
            in_fence = !in_fence;
        }
        let is_heading = !in_fence
            && line.starts_with('#')
            && line.chars().take_while(|c| *c == '#').count() <= level
            && line.chars().nth(level).is_some_and(|c| c == ' ');
        if found && is_heading {
            break;
        }
        if line == heading {
            found = true;
        }
        if found {
            out.push(line);
        }
    }
    assert!(found, "no section {heading:?}");
    out.join("\n")
}

fn without_comments(block: &str) -> String {
    block
        .lines()
        .filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_guide_has_the_tmux_and_the_zellij_block() {
    let text = guide();
    assert!(!block(&text, "<!-- tmux.conf -->").trim().is_empty());
    assert!(!block(&text, "<!-- config.kdl -->").trim().is_empty());
}

#[test]
fn the_tmux_block_turns_set_clipboard_on() {
    let tmux = block(&guide(), "<!-- tmux.conf -->");
    assert!(
        tmux.lines().any(|l| l.trim() == "set -s set-clipboard on"),
        "{tmux}"
    );
}

#[test]
fn the_zellij_block_does_not_set_copy_command() {
    let zellij = without_comments(&block(&guide(), "<!-- config.kdl -->"));
    assert!(!zellij.contains("copy_command"), "{zellij}");
}

#[test]
fn the_guide_starts_with_the_readers_own_check() {
    let text = guide();
    let intro = &text[..text.find("\n## kitty").expect("the kitty section")];
    assert!(intro.contains("pathlamp caps"), "{intro}");
    assert!(intro.contains("clip.policy"), "{intro}");
}

#[test]
fn there_is_one_section_per_layer_and_the_survival_table() {
    let text = guide();
    for heading in [
        "## kitty",
        "## ssh and et",
        "## zellij",
        "## tmux",
        "## mosh",
        "## What survives the chain",
    ] {
        section(&text, heading);
    }
}

#[test]
fn the_zellij_section_names_the_version_the_fix_and_copy_command() {
    let zellij = section(&guide(), "## zellij");
    assert!(zellij.contains("0.45.1"), "{zellij}");
    assert!(zellij.contains("#5527"), "{zellij}");
    assert!(zellij.contains("copy_command"), "{zellij}");
    assert!(zellij.contains("unset"), "{zellij}");
}

#[test]
fn the_tmux_section_names_the_default_it_overrides() {
    let tmux = section(&guide(), "## tmux");
    assert!(tmux.contains("external"), "{tmux}");
    assert!(tmux.contains("3.5a"), "{tmux}");
}

#[test]
fn the_mosh_section_claims_no_full_support() {
    let mosh = section(&guide(), "## mosh");
    assert!(mosh.contains("partial"), "{mosh}");
    assert!(
        mosh.contains("not supported") || mosh.contains("unsupported"),
        "{mosh}"
    );
    assert!(!mosh.to_lowercase().contains("full"), "{mosh}");
}

#[test]
fn what_the_research_marks_unverified_is_marked_in_the_guide() {
    let text = guide();
    let tmux = section(&text, "## tmux");
    assert!(
        tmux.contains("32 KB") && tmux.contains("unverified"),
        "{tmux}"
    );
}

#[test]
fn the_vte_section_says_that_a_copy_by_osc_52_is_refused_and_what_to_do() {
    let vte = section(
        &guide(),
        "## Ptyxis, GNOME Terminal and other VTE terminals",
    );
    assert!(vte.contains("refuse"), "{vte}");
    assert!(vte.contains("Shift"), "{vte}");
    assert!(vte.contains("clipboard=native"), "{vte}");
    assert!(!vte.contains("reports a copy"), "{vte}");
    assert!(!vte.contains("osc52: false (default)"), "{vte}");
}
