//! `docs/scripting-guide.md` kept honest: the scripts it shows are the
//! checked scripts under `examples/scripts/`, every command it names
//! exists, it lists no command by hand, and its "Words used" section
//! defines the scripting terms.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

const EVENTS: [&str; 9] = [
    "doc.opened",
    "doc.reloaded",
    "nav.moved",
    "search.progressed",
    "search.finished",
    "sel.changed",
    "job.finished",
    "session.closing",
    "sym.upgraded",
];

/// Dotted words that are file names, not commands.
const FILE_ENDINGS: [&str; 9] = [
    "md", "sh", "toml", "sock", "rs", "py", "json", "expected", "lock",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    fs::read_to_string(root().join(relative))
        .unwrap_or_else(|e| panic!("cannot read {relative}: {e}"))
}

fn guide_text() -> String {
    read("docs/scripting-guide.md")
}

/// The fenced blocks of a document: (info string, lines).
fn blocks(text: &str) -> Vec<(String, Vec<String>)> {
    let mut found = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    for line in text.lines() {
        if let Some(info) = line.trim_start().strip_prefix("```") {
            match current.take() {
                Some(block) => found.push(block),
                None => current = Some((info.trim().to_string(), Vec::new())),
            }
        } else if let Some((_, lines)) = current.as_mut() {
            lines.push(line.to_string());
        }
    }
    found
}

#[test]
fn guide_exists_and_links_to_the_generated_reference() {
    let guide = guide_text();
    assert!(guide.contains("commands.md"), "link to docs/commands.md");
    assert!(guide.contains("command-api.md"), "link to the contract");
    assert!(guide.contains("configuration.md"), "link for user commands");
    assert!(
        guide
            .to_lowercase()
            .contains("no embedded scripting language"),
        "the framing device"
    );
}

#[test]
fn readme_links_the_guide() {
    assert!(read("README.md").contains("docs/scripting-guide.md"));
}

#[test]
fn guide_lists_no_command_by_hand() {
    for line in guide_text().lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let header = line.trim_start().starts_with('|')
            && cells
                .get(1)
                .is_some_and(|c| c.eq_ignore_ascii_case("command"));
        assert!(!header, "a table with a Command column: {line}");
    }
}

#[test]
fn shown_scripts_are_the_checked_scripts() {
    let guide = guide_text();
    let mut shown = HashSet::new();
    for (_, lines) in blocks(&guide) {
        let Some(first) = lines.first() else { continue };
        let Some(name) = first.strip_prefix("# examples/scripts/") else {
            continue;
        };
        let name = name.trim();
        let is_script = name.ends_with(".sh");
        assert!(is_script || name.ends_with(".expected"), "{name}");
        let source = read(&format!("examples/scripts/{name}"));
        for line in &lines[1..] {
            let line = line.trim();
            if line.is_empty() || (is_script && line.starts_with('#')) {
                continue;
            }
            assert!(
                source.lines().any(|l| l.trim() == line),
                "{name}: line not in the file: {line}"
            );
        }
        shown.insert(name.to_string());
    }
    for needed in [
        "batch.sh",
        "batch.expected",
        "events-stream.sh",
        "events-stream.expected",
        "open-count.sh",
        "open-count.expected",
        "render.sh",
        "render.expected",
        "search-tree.sh",
        "search-tree.expected",
    ] {
        assert!(shown.contains(needed), "no block for {needed}");
    }
    assert!(guide.contains("lib/common.sh"), "the pattern for a server");
    assert!(guide.contains("start_server"));
}

#[test]
fn every_script_named_exists() {
    let guide = guide_text();
    for word in guide.split(|c: char| !(c.is_alphanumeric() || "-_./".contains(c))) {
        if let Some(rest) = word.strip_prefix("examples/scripts/") {
            let rest = rest.trim_end_matches('.');
            assert!(
                root().join("examples/scripts").join(rest).exists(),
                "no such script: {word}"
            );
        }
    }
}

#[test]
fn every_command_token_exists() {
    let reference = read("docs/commands.md");
    let mut known: HashSet<String> = EVENTS.iter().map(|e| e.to_string()).collect();
    for line in reference.lines() {
        if let Some(name) = line.strip_prefix("### `").and_then(|l| l.strip_suffix('`')) {
            known.insert(name.to_string());
        }
    }
    // Error kinds (`rpc.unknown_method`) are named in the contract.
    let contract = read("docs/command-api.md");
    let errors = contract
        .split("### Error codes")
        .nth(1)
        .and_then(|s| s.split("\n## ").next())
        .expect("the error codes of command-api.md");
    for word in errors.split('`').skip(1).step_by(2) {
        known.insert(word.to_string());
    }
    // The Python example is not a checked script: its `socket.connect`
    // is not a command, so fenced `python` blocks are left out.
    let mut guide = String::new();
    let mut in_python = false;
    for line in guide_text().lines() {
        if let Some(info) = line.trim_start().strip_prefix("```") {
            in_python = !in_python && info.trim() == "python";
        } else if !in_python {
            guide.push_str(line);
            guide.push('\n');
        }
    }
    let chars: Vec<char> = guide.chars().collect();
    let word = |c: char| c.is_ascii_lowercase() || c == '_';
    let glued = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || "/-_".contains(c));
    let mut checked = 0;
    let mut i = 0;
    while i < chars.len() {
        if !word(chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && word(chars[i]) {
            i += 1;
        }
        if i + 1 < chars.len() && chars[i] == '.' && word(chars[i + 1]) {
            let mut j = i + 1;
            while j < chars.len() && word(chars[j]) {
                j += 1;
            }
            let before = start.checked_sub(1).map(|b| chars[b]);
            let after = chars.get(j).copied();
            let token: String = chars[start..j].iter().collect();
            let ending = token.rsplit('.').next().unwrap_or("");
            let more_dots = after == Some('.') && chars.get(j + 1).is_some_and(|c| word(*c));
            let skip = FILE_ENDINGS.contains(&ending)
                || more_dots
                || glued(before)
                || before == Some('.')
                || glued(after);
            if !skip {
                checked += 1;
                assert!(known.contains(&token), "unknown command or event: {token}");
            }
            i = j;
        }
    }
    assert!(checked > 20, "only {checked} command tokens found");
}

#[test]
fn words_used_defines_the_scripting_terms() {
    let guide = guide_text();
    let section = guide
        .split("\n## ")
        .find(|s| s.starts_with("Words used"))
        .expect("a `## Words used` section");
    let entries: Vec<String> = section
        .lines()
        .filter_map(|l| l.strip_prefix("* **").or_else(|| l.strip_prefix("- **")))
        .filter_map(|l| l.split("**").next())
        .map(str::to_lowercase)
        .collect();
    for term in [
        "command",
        "namespace",
        "dispatcher",
        "session",
        "socket",
        "pathlamp run",
        "pathlamp ctl",
        "job",
        "job handle",
        "event",
        "subscription",
        "seq",
        "hook",
        "user command",
        "layer",
        "stability",
        "frame",
    ] {
        assert!(
            entries.iter().any(|e| e.contains(term)),
            "no bold entry for `{term}` in Words used"
        );
    }
    assert!(section.contains("one redraw"), "what a frame is");
    assert!(section.contains("time budget"), "a frame is a time budget");
}
