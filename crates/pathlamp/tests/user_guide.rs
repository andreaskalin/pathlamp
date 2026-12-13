//! `docs/user-guide.md`, checked against the program: its key tables
//! against `keys.effective` (vi profile, empty configuration), its typed
//! examples against `examples/scripts/user-guide.sh` and its expected
//! output, and its shape (what comes first, which headings it may have).
//! The binary crate's tests are not packaged, so reading outside the
//! crate is fine.

mod common;

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Stdio;

use serde_json::Value;

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn read(relative: &str) -> String {
    fs::read_to_string(repo_root().join(relative))
        .unwrap_or_else(|e| panic!("cannot read {relative}: {e}"))
}

fn guide() -> String {
    read("docs/user-guide.md")
}

fn exists(relative: &str) -> bool {
    repo_root().join(relative).exists()
}

/// The `##` headings of a markdown text, outside fenced blocks.
fn h2_headings(text: &str) -> Vec<String> {
    let mut fenced = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        } else if !fenced && let Some(rest) = line.strip_prefix("## ") {
            out.push(rest.trim().to_owned());
        }
    }
    out
}

/// The body of the `##` section called `name`, up to the next `##`.
fn section(text: &str, name: &str) -> String {
    let mut fenced = false;
    let mut inside = false;
    let mut body = String::new();
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && line.starts_with("## ") {
            inside = line[3..].trim() == name;
            continue;
        }
        if inside {
            body.push_str(line);
            body.push('\n');
        }
    }
    assert!(!body.is_empty(), "no `## {name}` section");
    body
}

fn scratch(name: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix(&format!("pathlamp-guide-{name}-"))
        .tempdir()
        .unwrap();
    fs::create_dir_all(dir.path().join("xdg/codeless")).unwrap();
    dir
}

/// The `(keys, command)` pairs `keys.effective context=CONTEXT` reports
/// with the default (vi) profile and an empty configuration.
fn effective(context: &str) -> HashSet<(String, String)> {
    let tmp = scratch(context);
    let dir = tmp.path();
    let output = common::codeless()
        .args(["run", "keys.effective", &format!("context={context}")])
        .current_dir(repo_root())
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    result["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            (
                b["keys"].as_str().unwrap().to_owned(),
                b["command"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The cells of a table row, trimmed.
fn cells(row: &str) -> Vec<&str> {
    row.trim()
        .trim_start_matches('|')
        .trim_end_matches('|')
        .split(" | ")
        .map(str::trim)
        .collect()
}

/// The text of a code span that fills a cell, read by CommonMark's rule:
/// fenced with a run of backticks, one space of padding stripped on each
/// side when both are there and the text is not all spaces.
fn code(cell: &str) -> &str {
    let cell = cell.trim();
    let fence = cell.len() - cell.trim_start_matches('`').len();
    assert!(
        fence > 0 && cell.len() > 2 * fence && cell.ends_with(&"`".repeat(fence)),
        "not a code span: {cell}"
    );
    let text = &cell[fence..cell.len() - fence];
    if text.starts_with(' ') && text.ends_with(' ') && !text.trim_matches(' ').is_empty() {
        &text[1..text.len() - 1]
    } else {
        text
    }
}

/// Every table under a `<!-- keys: CONTEXT -->` comment: the context and
/// the rows (the cells), the header and the rule line left out.
fn key_tables(text: &str) -> Vec<(String, Vec<Vec<String>>)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut tables = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(context) = lines[i]
            .trim()
            .strip_prefix("<!-- keys:")
            .and_then(|r| r.strip_suffix("-->"))
        else {
            i += 1;
            continue;
        };
        let context = context.trim().to_owned();
        i += 1;
        while i < lines.len() && !lines[i].starts_with('|') {
            i += 1;
        }
        let mut rows = Vec::new();
        while i < lines.len() && lines[i].starts_with('|') {
            rows.push(cells(lines[i]).iter().map(|c| (*c).to_owned()).collect());
            i += 1;
        }
        assert!(rows.len() > 2, "the table of `{context}` has no rows");
        tables.push((context, rows.split_off(2)));
    }
    tables
}

#[test]
fn readme_links_the_guide() {
    assert!(read("README.md").contains("docs/user-guide.md"));
}

#[test]
fn getting_it_names_only_what_exists() {
    let body = section(&guide(), "Getting it");
    assert!(body.contains("cargo build --release"));
    assert!(body.contains("cargo install --path crates/pathlamp"));
    assert!(!body.contains("cargo install codeless"));
    assert!(!body.contains("http"), "a download link");
    let lower = body.to_lowercase();
    for name in [
        "apt", "brew", "homebrew", "pacman", "dnf", "yum", "snap", "flatpak", "winget", "scoop",
        "choco", "nix", "npm", "pip", "aur",
    ] {
        assert!(
            !lower
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w == name),
            "a package manager: {name}"
        );
    }
}

#[test]
fn the_first_paragraph_says_codeless_never_writes() {
    let text = guide();
    let mut lines = text.lines();
    assert!(lines.next().unwrap().starts_with("# "), "the title first");
    let paragraph: Vec<&str> = lines
        .skip_while(|l| l.trim().is_empty())
        .take_while(|l| !l.trim().is_empty())
        .collect();
    let first = paragraph.join(" ");
    assert!(!first.starts_with('#'), "a heading before any paragraph");
    assert!(first.contains("not an editor"), "{first}");
    assert!(first.contains("never writes to a file"), "{first}");
}

#[test]
fn key_tables_are_vi_bindings() {
    let text = guide();
    let tables = key_tables(&text);
    let contexts: HashSet<&str> = tables.iter().map(|(c, _)| c.as_str()).collect();
    assert!(contexts.contains("document"), "no table for document");
    assert!(contexts.contains("toc"), "no table for toc");
    for (context, rows) in &tables {
        let bindings = effective(context);
        for row in rows {
            assert_eq!(row.len(), 3, "{context}: {row:?}");
            let command = code(&row[2]);
            for key in row[0].split(", ") {
                let key = code(key);
                assert!(
                    bindings.contains(&(key.to_owned(), command.to_owned())),
                    "{context}: no vi binding of `{key}` to `{command}`"
                );
            }
        }
    }
}

#[test]
fn no_heading_repeats_another_document() {
    let own = h2_headings(&guide());
    assert!(!own.is_empty());
    let mut checked = 0;
    for other in [
        "docs/configuration.md",
        "docs/command-api.md",
        "docs/scripting-guide.md",
        "docs/terminal-setup.md",
        "docs/keys.md",
    ] {
        if !exists(other) {
            continue;
        }
        checked += 1;
        let theirs = h2_headings(&read(other));
        // Every guide has its own "Words used" section (Andreas,
        // 2026-10-31), so that heading may repeat.
        for heading in own.iter().filter(|heading| *heading != "Words used") {
            assert!(
                !theirs.contains(heading),
                "`## {heading}` is also a heading of {other}"
            );
        }
    }
    assert!(checked >= 3);
}

#[test]
fn the_guide_links_the_documents_it_leaves_to() {
    let text = guide();
    for target in [
        "configuration.md",
        "command-api.md",
        "scripting-guide.md",
        "terminal-setup.md",
    ] {
        assert!(text.contains(&format!("]({target}")), "no link to {target}");
    }
}

#[test]
fn the_guide_links_the_key_sheet() {
    assert!(guide().contains("](keys.md"));
}

#[test]
fn words_used_defines_every_term() {
    let body = section(&guide(), "Words used");
    let entries: Vec<String> = body
        .lines()
        .filter_map(|l| {
            let l = l.trim_start_matches("- ").trim_start_matches("* ");
            let rest = l.strip_prefix("**")?;
            let end = rest.find("**")?;
            Some(rest[..end].trim_end_matches(':').to_lowercase())
        })
        .collect();
    for term in [
        "command",
        "key context",
        "document",
        "results document",
        "pane",
        "mark",
        "bookmark",
        "history",
        "hook",
        "user command",
        "job",
        "watcher",
        "status line",
        "profile",
    ] {
        assert!(
            entries
                .iter()
                .any(|e| e == term || *e == format!("the {term}")),
            "no bold entry for `{term}` in {entries:?}"
        );
    }
}

const MARKER: &str = "# examples/scripts/user-guide.sh";

/// The fenced blocks that start with the marker line: for each, the
/// command lines (they start with `codeless `) and the output lines.
fn typed_blocks(text: &str) -> Vec<(Vec<String>, Vec<String>)> {
    let mut blocks = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in text.lines() {
        if line.starts_with("```") {
            if let Some(block) = current.take() {
                if block.first() == Some(&MARKER) {
                    let (commands, output): (Vec<&str>, Vec<&str>) = block[1..]
                        .iter()
                        .filter(|l| !l.trim().is_empty())
                        .partition(|l| l.starts_with("codeless "));
                    blocks.push((
                        commands.iter().map(|s| (*s).to_owned()).collect(),
                        output.iter().map(|s| (*s).to_owned()).collect(),
                    ));
                }
            } else {
                current = Some(Vec::new());
            }
        } else if let Some(block) = current.as_mut() {
            block.push(line);
        }
    }
    blocks
}

#[test]
fn typed_examples_are_in_the_script_and_its_expected_output() {
    let script = read("examples/scripts/user-guide.sh");
    let expected = read("examples/scripts/user-guide.expected");
    let expected_lines: HashSet<&str> = expected.lines().collect();
    let blocks = typed_blocks(&guide());
    assert!(!blocks.is_empty(), "no `{MARKER}` block in the guide");
    let mut commands = 0;
    let mut outputs = 0;
    for (block_commands, block_output) in &blocks {
        for command in block_commands {
            commands += 1;
            assert!(
                script.lines().any(|l| l.contains(command.as_str())),
                "not in the script: {command}"
            );
        }
        for line in block_output {
            outputs += 1;
            assert!(
                expected_lines.contains(line.as_str()),
                "not in user-guide.expected: {line}"
            );
        }
    }
    assert!(commands >= 2 && outputs >= 2);
}

#[test]
fn code_reads_a_cell_fenced_with_double_backticks() {
    assert_eq!(code("`j`"), "j");
    assert_eq!(code("`` ` ``"), "`");
    assert_eq!(code("`` ` <char> ``"), "` <char>");
    assert_eq!(code("``a`b``"), "a`b");
}
