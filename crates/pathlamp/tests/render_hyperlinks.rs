//! Hyperlinks in `pathlamp render`, as a black box on the bytes it
//! writes: OSC 8 around a link's text when `caps.osc8` is set (here by
//! `TERM`), nothing at all when it is not (tier C, a multiplexer that
//! drops it). Decisions the tests pin are listed in
//! `pathlamp-term/tests/hyperlink.rs`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// `pathlamp ARGS` with no configuration and no terminal variables
/// beyond `env`; its standard output.
fn pathlamp(env: &[(&str, &str)], args: &[&str]) -> String {
    let output = common::pathlamp()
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
fn fixture(name: &str, content: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render hl \u{e5} ")
        .tempdir()
        .unwrap();
    // The file is reached through a link, as `/var` is a link to
    // `/private/var` on macOS.
    std::fs::create_dir(dir.path().join("files")).unwrap();
    link(&dir.path().join("files"), &dir.path().join("via"));
    std::fs::write(dir.path().join("files").join(name), content).unwrap();
    // pathlamp reports canonical paths; so does the expected value.
    let path = dir.path().join("via").join(name).canonicalize().unwrap();
    (dir, path)
}

#[cfg(unix)]
fn link(target: &Path, at: &Path) {
    std::os::unix::fs::symlink(target, at).unwrap();
}

#[cfg(not(unix))]
fn link(target: &Path, at: &Path) {
    let _ = (target, at);
}

fn render(env: &[(&str, &str)], file: &Path, extra: &[&str]) -> String {
    let mut args = vec!["render", file.to_str().unwrap(), "--color=always"];
    args.extend_from_slice(extra);
    pathlamp(env, &args)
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

fn has_osc8(out: &str) -> bool {
    out.contains("\x1b]8")
}

/// The text without any escape sequence.
fn visible(out: &str) -> String {
    let mut text = String::new();
    let mut rest = out;
    while let Some(c) = rest.chars().next() {
        if let Some(osc) = rest.strip_prefix("\x1b]") {
            rest = osc.find("\x1b\\").map_or("", |end| &osc[end + 2..]);
        } else if let Some(csi) = rest.strip_prefix("\x1b[") {
            rest = csi
                .find(|c: char| c.is_ascii_alphabetic())
                .map_or("", |end| &csi[end + 1..]);
        } else {
            text.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    text
}

fn hostname() -> String {
    let output = Command::new("hostname").output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

const DOC: &str = "A [docs](https://example.com/x) link and [mail](mailto:me@example.com).\n";

// Criterion 1.

#[test]
fn a_link_is_wrapped_in_osc_8_when_the_terminal_supports_it() {
    let (_dir, file) = fixture("doc.md", DOC);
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
fn osc_8_changes_no_visible_text() {
    let (_dir, file) = fixture("doc.md", DOC);
    let on = render(&KITTY, &file, &[]);
    let plain = pathlamp(&[], &["render", file.to_str().unwrap()]);
    assert_eq!(visible(&on), plain);
}

#[test]
fn a_relative_link_is_a_file_uri_with_the_host_and_the_encoded_path() {
    let (_dir, file) = fixture("doc.md", "[note](<notes/\u{e5} b.md>)\n");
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
    let (_dir, file) = fixture(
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

#[test]
fn readme_has_well_formed_hyperlinks_and_the_same_text() {
    let out = pathlamp(&KITTY, &["render", "README.md", "--color=always"]);
    hyperlinks(&out).unwrap_or_else(|e| panic!("{e}"));
    for line in out.lines() {
        hyperlinks(line).unwrap_or_else(|e| panic!("{e}: {line:?}"));
    }
    let plain = pathlamp(&[], &["render", "README.md"]);
    assert_eq!(visible(&out), plain);
}

// Criteria 2 and 4: no OSC 8 where the terminal cannot have it.

#[test]
fn tier_c_never_emits_osc_8() {
    let (_dir, file) = fixture("doc.md", DOC);
    for term in ["vt100", "vt220", "linux", "dumb"] {
        let out = render(&[("TERM", term)], &file, &[]);
        assert!(!has_osc8(&out), "{term}: {out:?}");
        assert!(visible(&out).contains("A docs link and mail."), "{term}");
    }
    let readme = pathlamp(
        &[("TERM", "vt100")],
        &["render", "README.md", "--color=always"],
    );
    assert!(!has_osc8(&readme), "{readme:?}");
}

#[test]
fn a_multiplexer_that_drops_osc_8_gets_none() {
    let (_dir, file) = fixture("doc.md", DOC);
    let env = [
        ("TERM", "xterm-kitty"),
        ("TMUX", "/run/tmux-1000/default,1,0"),
    ];
    let out = render(&env, &file, &[]);
    assert!(!has_osc8(&out), "{out:?}");
    assert!(visible(&out).contains("A docs link and mail."));
}

#[test]
fn uncoloured_output_has_no_escape_sequence_even_on_a_kitty() {
    let (_dir, file) = fixture("doc.md", DOC);
    let out = pathlamp(&KITTY, &["render", file.to_str().unwrap(), "--color=never"]);
    assert!(!out.contains('\x1b'), "{out:?}");
    let piped = pathlamp(&KITTY, &["render", file.to_str().unwrap()]);
    assert_eq!(piped, out);
}

// Only the document's own links.

#[test]
fn link_like_text_in_code_and_in_a_text_file_is_never_a_hyperlink() {
    let (_dir_code, code) = fixture(
        "code.md",
        "```\nhttps://example.com/raw [x](https://example.com/y)\n```\n",
    );
    let out = render(&KITTY, &code, &[]);
    assert!(!has_osc8(&out), "{out:?}");
    assert!(visible(&out).contains("https://example.com/raw"));
    let (_dir_text, text) = fixture(
        "note.txt",
        "see https://example.com/raw and <https://e.com/>\n",
    );
    let out = render(&KITTY, &text, &[]);
    assert!(!has_osc8(&out), "{out:?}");
    assert!(visible(&out).contains("https://example.com/raw"));
}

#[test]
fn a_dangerous_scheme_an_anchor_and_a_footnote_are_plain_text() {
    let (_dir, file) = fixture(
        "schemes.md",
        "# Top\n\n[a](javascript:alert(1)) [b](data:text/html,x) [c](#top) d[^1]\n\n[^1]: note\n",
    );
    let out = render(&KITTY, &file, &[]);
    assert!(!has_osc8(&out), "{out:?}");
    assert!(visible(&out).contains("a b c d"), "{out:?}");
}

#[test]
fn a_hostile_link_target_cannot_break_out_of_the_sequence() {
    for target in [
        "https://e.com/a\x07b",
        "https://e.com/a\x1b\\b",
        "https://e.com/a\x1b]8;;https://evil.example/\x1b\\b",
        "https://e.com/a\u{9c}b\u{9b}31m",
        "https://e.com/a;id=evil",
        "https://e.com/a\u{2028}b",
    ] {
        let (_dir, file) = fixture("hostile.md", &format!("[text](<{target}>)\n"));
        let out = render(&KITTY, &file, &[]);
        let links = hyperlinks(&out).unwrap_or_else(|e| panic!("{target:?}: {e}: {out:?}"));
        assert!(links.len() <= 1, "{target:?}: {out:?}");
        assert!(!out.contains("evil.example/\x1b"), "{target:?}: {out:?}");
        assert!(visible(&out).contains("text"), "{target:?}: {out:?}");
    }
}

// Criterion 5: the parsed target is the one in the file.

#[test]
fn link_targets_in_the_parsed_document_are_unchanged() {
    let (_dir, file) = fixture(
        "targets.md",
        "[a](notes/b.md) [b](<d \u{e9}/f g.md>) <https://e.com/x> [c](#top) [d](mailto:m@e.com)\n",
    );
    let out = common::pathlamp()
        .args([
            "run",
            "doc.parse",
            &format!("path={}", file.to_str().unwrap()),
        ])
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let mut targets = Vec::new();
    collect(&result["document"]["blocks"], &mut targets);
    assert_eq!(
        targets,
        [
            "notes/b.md",
            "d \u{e9}/f g.md",
            "https://e.com/x",
            "#top",
            "mailto:m@e.com"
        ]
    );
}

fn collect(value: &serde_json::Value, targets: &mut Vec<String>) {
    match value {
        serde_json::Value::Array(items) => items.iter().for_each(|v| collect(v, targets)),
        serde_json::Value::Object(map) => {
            if let Some(target) = map.get("link").and_then(|l| l.get("target")) {
                targets.push(target.as_str().unwrap().to_owned());
            }
            map.values().for_each(|v| collect(v, targets));
        }
        _ => {}
    }
}
