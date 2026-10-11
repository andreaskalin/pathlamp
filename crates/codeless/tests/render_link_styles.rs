//! `codeless render --color always`: a link's text is drawn as a link
//! whatever is inside it, and a link inside emphasis keeps the emphasis.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn fixture(content: &str) -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-render-links-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("links.md");
    std::fs::write(&path, content).unwrap();
    path
}

fn render(content: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(["render", "--color", "always"])
        .arg(fixture(content))
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .env("TERM", "xterm-kitty")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// The visible text of `out` in pieces, each with the SGR parameters in
/// force: OSC 8 sequences are dropped, a reset clears the parameters.
fn pieces(out: &str) -> Vec<(Vec<String>, String)> {
    let mut found: Vec<(Vec<String>, String)> = Vec::new();
    let mut params: Vec<String> = Vec::new();
    let mut rest = out;
    while let Some(c) = rest.chars().next() {
        if let Some(osc) = rest.strip_prefix("\x1b]") {
            let end = osc.find("\x1b\\").expect("OSC 8 is terminated");
            rest = &osc[end + 2..];
        } else if let Some(csi) = rest.strip_prefix("\x1b[") {
            let end = csi.find('m').expect("SGR");
            params = match &csi[..end] {
                "0" | "" => Vec::new(),
                set => set.split(';').map(str::to_owned).collect(),
            };
            rest = &csi[end + 1..];
        } else {
            match found.last_mut() {
                Some((p, text)) if *p == params => text.push(c),
                _ => found.push((params.clone(), c.to_string())),
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    found
}

fn params_of(out: &str, word: &str) -> Vec<String> {
    pieces(out)
        .into_iter()
        .find(|(_, text)| text == word)
        .unwrap_or_else(|| panic!("no piece {word:?} in {:?}", pieces(out)))
        .0
}

const DOC: &str = "A [plain](a.md) and [**bold**](b.md) and **[inner](c.md)** and \
                   [`code`](d.md) and [*em*](e.md) and ~~[struck](s.md)~~.\n";

#[test]
fn every_links_text_is_underlined_and_keeps_its_emphasis() {
    let out = render(DOC);
    for (word, modifier) in [
        ("plain", None),
        ("bold", Some("1")),
        ("inner", Some("1")),
        ("em", Some("3")),
        ("struck", Some("9")),
    ] {
        let p = params_of(&out, word);
        assert!(p.contains(&"4".to_owned()), "{word}: underlined, {p:?}");
        assert!(p.contains(&"94".to_owned()), "{word}: link colour, {p:?}");
        if let Some(m) = modifier {
            assert!(p.contains(&m.to_owned()), "{word}: {m}, {p:?}");
        }
    }
}

#[test]
fn a_code_span_in_a_link_keeps_its_colour_and_is_underlined() {
    let p = params_of(&render(DOC), "code");
    assert!(p.contains(&"4".to_owned()), "{p:?}");
    assert!(p.contains(&"31".to_owned()), "{p:?}");
    assert!(!p.contains(&"94".to_owned()), "{p:?}");
}

#[test]
fn text_outside_links_is_as_before() {
    let out = render("plain **loud** and `code` and ~~gone~~ end\n");
    assert_eq!(params_of(&out, "loud"), ["1"]);
    assert_eq!(params_of(&out, "code"), ["1", "31"]);
    assert_eq!(params_of(&out, "gone"), ["9"]);
    assert!(
        pieces(&out)
            .iter()
            .all(|(p, _)| !p.contains(&"4".to_owned()))
    );
}
