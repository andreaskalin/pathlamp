//! That pathlamp is made with AI, said by the program and the READMEs
//! (P109): one line at the end of the help, and one long text in
//! `--acknowledgements`, `README.md` and the crate's `README.md`.

mod common;

use std::process::Stdio;

/// The last line of the help.
const LINE: &str = "Written largely by AI (Claude), directed by Andreas Kalin.";

/// The long text, as [`normalise`] gives it.
const TEXT: &str = "Made with AI. Nearly all of pathlamp's code, tests and \
    documentation were written by AI (Anthropic's Claude), directed by \
    Andreas Kalin, who decides what it does and how it should behave. \
    Changes are tested automatically and reviewed mainly by AI, mostly \
    Claude but also others, such as OpenAI's Codex; not every line has been \
    read by a human.";

/// The standard output of `pathlamp ARGS`, which must succeed.
fn stdout(args: &[&str]) -> String {
    let output = common::pathlamp()
        .args(args)
        .env_remove("PATHLAMP")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// A file of the repository, named from its root. The published crate
/// has neither the root nor these tests (`exclude` in `Cargo.toml`).
fn root_file(name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(name)).unwrap()
}

/// `text` without markdown quoting and emphasis, and with every run of
/// white space, line breaks included, as one space.
fn normalise(text: &str) -> String {
    text.lines()
        .map(|line| line.trim_start().trim_start_matches('>'))
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['*', '_', '`'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The paragraphs of `text` that begin as the long text does, each
/// normalised. A line with only a quoting mark ends a paragraph.
fn long_texts(text: &str) -> Vec<String> {
    let mut paragraphs = vec![String::new()];
    for line in text.lines() {
        if normalise(line).is_empty() {
            paragraphs.push(String::new());
        } else {
            let paragraph = paragraphs.last_mut().unwrap();
            paragraph.push_str(line);
            paragraph.push('\n');
        }
    }
    paragraphs
        .iter()
        .map(|paragraph| normalise(paragraph))
        .filter(|paragraph| paragraph.starts_with("Made with AI."))
        .collect()
}

#[test]
fn the_help_ends_with_the_line() {
    for flag in ["--help", "-h"] {
        let help = stdout(&[flag]);
        assert_eq!(
            help.trim_end().lines().last(),
            Some(LINE),
            "{flag}:\n{help}"
        );
    }
}

#[test]
fn the_man_page_has_the_line() {
    let page = stdout(&["--generate", "man"]);
    assert!(page.contains(LINE), "{page}");
}

#[test]
fn the_acknowledgements_have_the_text_before_the_third_party_software() {
    let text = stdout(&["--acknowledgements"]);
    let own = root_file("LICENSE");
    let after_licence = text
        .strip_prefix(own.trim_end())
        .expect("pathlamp's own licence comes first");
    let (before, _) = after_licence
        .split_once("\n# Third-party software\n")
        .expect("the third-party part");
    assert_eq!(long_texts(before), [TEXT], "between the two:\n{before}");
}

#[test]
fn the_readme_has_the_text_near_the_top() {
    let readme = root_file("README.md");
    let (top, _) = readme
        .split_once("\n## Building\n")
        .expect("the section on building");
    assert_eq!(
        long_texts(top),
        [TEXT],
        "above the building section:\n{top}"
    );
}

#[test]
fn the_readme_of_the_crate_has_the_text() {
    let readme = root_file("crates/pathlamp/README.md");
    assert_eq!(long_texts(&readme), [TEXT], "{readme}");
}

#[test]
fn the_help_and_pages_of_the_subcommands_do_not_have_the_line() {
    for name in ["run", "caps", "render", "serve", "ctl"] {
        let help = stdout(&[name, "--help"]);
        assert!(!help.contains("Written largely by AI"), "{name}:\n{help}");
        let page = stdout(&["--generate", &format!("man:{name}")]);
        assert!(!page.contains("Written largely by AI"), "{name}:\n{page}");
    }
}
