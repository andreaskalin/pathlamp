//! What a session that does not stream does with a pipe already, and
//! goes on doing: it is read to its end, once, whatever its name says of
//! its kind (story process-substitution-opens). A second read of a pipe
//! that has ended would wait for ever.
#![cfg(unix)]

mod common;
mod typed_pipes_common;

use serde_json::Value;
use typed_pipes_common::*;

const NAMES: [&str; 4] = ["p.md", "p.csv", "p.unknownext", "p"];

/// More than a pipe holds.
fn long() -> String {
    (1..=9000).map(|n| format!("row {n}\n")).collect()
}

/// `script` beside the named pipe `N`, to which one writer writes.
#[track_caller]
fn once(name: &str, script: &str) -> String {
    let place = Place::new();
    let path = place.pipe(name);
    let _writer = waiting_writer(&place, &path, &long());
    let script = script.replace('N', name);
    let (code, out, err) = place.bash(&script, "");
    assert_eq!(code, Some(0), "{script}: {err}");
    assert!(nobody_reads(&path));
    out
}

#[test]
fn guard_a_named_pipe_is_opened_once_and_read_to_its_end_by_run() {
    for name in NAMES {
        for method in ["doc.open", "nav.goto"] {
            let out = once(name, &format!("exec \"$P\" run {method} path=N"));
            let opened: Value = serde_json::from_str(&out).unwrap();
            assert!(opened["path"].as_str().unwrap().ends_with(name));
        }
        let out = once(name, "exec \"$P\" run doc.parse path=N");
        assert!(out.contains("row 9000"), "{name}");
    }
}

#[test]
fn guard_a_named_pipe_is_opened_once_and_read_to_its_end_by_render() {
    for name in NAMES {
        for script in [
            "exec \"$P\" render N",
            "exec \"$P\" --color always render N",
            "exec \"$P\" N",
        ] {
            let out = once(name, script);
            assert!(out.contains("9000"), "{name}: {script}");
        }
    }
}

#[test]
fn guard_a_substitution_is_parsed_and_rendered() {
    let place = Place::new();
    for script in [
        "exec \"$P\" run doc.parse path=<(printf '# Head\\n\\nwords\\n')",
        "exec \"$P\" render <(printf '# Head\\n\\nwords\\n')",
        "exec \"$P\" <(printf '# Head\\n\\nwords\\n')",
        "exec \"$P\" <(printf 'words\\n') other.md",
    ] {
        let (code, out, err) = place.bash(script, "");
        assert_eq!(code, Some(0), "{script}: {err}");
        assert!(out.contains("words"), "{script}: {out}");
    }
}
