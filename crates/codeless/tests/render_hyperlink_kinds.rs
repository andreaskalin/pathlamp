//! Which documents have hyperlinks in `codeless render`: markdown only.
//! In a document of another kind a link's target is not a URL or a path
//! from the document's directory (a search hit is `path:line`, a
//! directory entry a path of its own), so its links stay plain text.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn directory() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("codeless render kinds {}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("entry.md"), "[docs](https://example.com/x)\n").unwrap();
    dir
}

fn render(path: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(["render", path.to_str().unwrap(), "--color=always"])
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .env("TERM", "xterm-kitty")
        .env("COLORTERM", "truecolor")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_directory_listing_has_no_hyperlinks_and_a_markdown_file_in_it_has() {
    let dir = directory();
    let listing = render(&dir);
    assert!(listing.contains("entry.md"), "{listing:?}");
    assert!(!listing.contains("\x1b]8"), "{listing:?}");
    let file = render(&dir.join("entry.md"));
    assert!(
        file.contains("\x1b]8;;https://example.com/x\x1b\\docs\x1b]8;;\x1b\\"),
        "{file:?}"
    );
}
