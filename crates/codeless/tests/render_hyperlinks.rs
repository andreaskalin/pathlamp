//! Hyperlinks in `codeless render`, as a black box on the bytes it
//! writes: OSC 8 around a link's text when `caps.osc8` is set (here by
//! `TERM`), nothing at all when it is not (tier C, a multiplexer that
//! drops it). Decisions the tests pin are listed in
//! `codeless-term/tests/hyperlink.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// `codeless ARGS` with no configuration and no terminal variables
/// beyond `env`; its standard output.
fn codeless(env: &[(&str, &str)], args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(args)
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

const KITTY: [(&str, &str); 2] = [("TERM", "xterm-kitty"), ("COLORTERM", "truecolor")];

/// A fixture file in a directory of its own, whose name has a space and
/// a non-ASCII character.
fn fixture(name: &str, content: &str) -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless render hl \u{e5} {}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

fn render(env: &[(&str, &str)], file: &Path, extra: &[&str]) -> String {
    let mut args = vec!["render", file.to_str().unwrap(), "--color=always"];
    args.extend_from_slice(extra);
    codeless(env, &args)
}

/// One hyperlink found in a byte stream.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    uri: String,
    text: String,
}

/// Every OSC 8 hyperlink in `out`, or why the stream is malformed: a
/// hyperlink opened inside another, left open at a line end or at the
/// end of the output, a parameters field that is not empty, a URI that
/// is not printable ASCII, a control character in a link text.
fn hyperlinks(out: &str) -> Result<Vec<Found>, String> {
    let mut found = Vec::new();
    let mut open: Option<(String, String)> = None;
    let mut rest = out;
    while let Some(c) = rest.chars().next() {
        if let Some(osc) = rest.strip_prefix("\x1b]") {
            let end = osc
                .find("\x1b\\")
                .ok_or_else(|| format!("unterminated OSC: {rest:?}"))?;
            let body = &osc[..end];
            rest = &osc[end + 2..];
            let link = body
                .strip_prefix("8;")
                .ok_or_else(|| format!("another OSC: {body:?}"))?;
            let (params, uri) = link
                .split_once(';')
                .ok_or_else(|| format!("no URI field: {link:?}"))?;
            if !params.is_empty() {
                return Err(format!("parameters {params:?}"));
            }
            if let Some(bad) = uri.bytes().find(|b| !(0x21..=0x7e).contains(b)) {
                return Err(format!("byte {bad:#x} in the URI {uri:?}"));
            }
            match (uri.is_empty(), open.take()) {
                (false, None) => open = Some((uri.into(), String::new())),
                (false, Some(_)) => return Err("a hyperlink opened inside another".into()),
                (true, Some((uri, text))) => found.push(Found { uri, text }),
                (true, None) => return Err("a closer without an opener".into()),
            }
        } else if let Some(csi) = rest.strip_prefix("\x1b[") {
            let end = csi
                .find(|c: char| c.is_ascii_alphabetic())
                .ok_or("unterminated CSI")?;
            if !csi[end..].starts_with('m') {
                return Err(format!("CSI {:?} that is not SGR", &csi[..=end]));
            }
            rest = &csi[end + 1..];
        } else if c == '\x1b' {
            return Err(format!("a stray escape: {rest:?}"));
        } else {
            if let Some((_, text)) = open.as_mut() {
                if c.is_control() {
                    return Err(format!("{c:?} inside a hyperlink (a row ended?)"));
                }
                text.push(c);
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    match open {
        None => Ok(found),
        Some(_) => Err("a hyperlink left open".into()),
    }
}

fn hostname() -> String {
    let output = Command::new("hostname").output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

const DOC: &str = "A [docs](https://example.com/x) link and [mail](mailto:me@example.com).\n";

// Criterion 1.

#[test]
fn a_link_is_wrapped_in_osc_8_when_the_terminal_supports_it() {
    let file = fixture("doc.md", DOC);
    let out = render(&KITTY, &file, &[]);
    let links = hyperlinks(&out).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(
        links,
        vec![
            Found {
                uri: "https://example.com/x".into(),
                text: "docs".into()
            },
            Found {
                uri: "mailto:me@example.com".into(),
                text: "mail".into()
            },
        ]
    );
    assert!(
        out.contains("\x1b]8;;https://example.com/x\x1b\\"),
        "{out:?}"
    );
    assert!(out.contains("\x1b]8;;\x1b\\"), "{out:?}");
}

#[test]
fn a_relative_link_is_a_file_uri_with_the_host_and_the_encoded_path() {
    let file = fixture("doc.md", "[note](<notes/\u{e5} b.md>)\n");
    let out = render(&KITTY, &file, &[]);
    let dir = file.parent().unwrap().to_str().unwrap().to_owned();
    let encoded_dir: String = dir
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let links = hyperlinks(&out).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(
        links,
        vec![Found {
            uri: format!("file://{}{encoded_dir}/notes/%C3%A5%20b.md", hostname()),
            text: "note".into()
        }]
    );
}

#[test]
fn a_link_that_wraps_is_closed_at_each_row_end_and_reopened() {
    let file = fixture(
        "wrap.md",
        "[alpha beta gamma delta epsilon](https://example.com/w) tail\n",
    );
    let out = render(&KITTY, &file, &["--width", "14"]);
    let links = hyperlinks(&out).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert!(links.len() >= 2, "{links:?}");
    assert!(links.iter().all(|link| link.uri == "https://example.com/w"));
    for line in out.lines() {
        hyperlinks(line).unwrap_or_else(|e| panic!("{e}: {line:?}"));
    }
}

// Criteria 2 and 4: no OSC 8 where the terminal cannot have it.

// Only the document's own links.

// Criterion 5: the parsed target is the one in the file.
