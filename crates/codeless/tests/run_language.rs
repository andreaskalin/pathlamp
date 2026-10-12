//! `codeless run doc.parse` names the language of a source file, and
//! `codeless render --color always` colours a language beyond the first
//! eighteen, as a black box.

use std::path::Path;
use std::process::Command;

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn codeless(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(args)
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn parse_of_a_julia_file_reports_the_language_julia() {
    let out = codeless(&["run", "doc.parse", "path=fixtures/code/hello.jl"]);
    let result: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(result["document"]["kind"], "source");
    assert_eq!(result["document"]["language"], "julia");
}

#[test]
fn render_of_a_csharp_file_colours_its_keywords() {
    let out = codeless(&[
        "render",
        "--no-query",
        "--width",
        "80",
        "--color",
        "always",
        "fixtures/code/hello.cs",
    ]);
    let line = out
        .lines()
        .find(|l| l.contains("static"))
        .unwrap_or_else(|| panic!("no static line in {out:?}"));
    assert!(line.contains('\x1b'), "{line:?}");
    assert!(line.contains("static\x1b[0m"), "{line:?}");
}
