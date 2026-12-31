//! Every file of the repository can be checked out on Windows, where some
//! names are taken, some characters are not allowed, and upper and lower
//! case are the same.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

fn files() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "git ls-files failed: {output:?}");
    let names = String::from_utf8(output.stdout).unwrap();
    names.split_terminator('\0').map(str::to_owned).collect()
}

/// Whether Windows can have `name` in a directory. A name of a device is
/// taken with any suffix (`nul.rs`).
fn allowed(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_lowercase();
    let numbered = |device: &str| {
        let number = stem.strip_prefix(device);
        number.is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
    };
    let is_device =
        ["con", "prn", "aux", "nul"].contains(&stem.as_str()) || numbered("com") || numbered("lpt");
    let has_bad = name.contains(|c: char| c.is_control() || r#"<>:"|?*\"#.contains(c));
    !is_device && !has_bad && !name.ends_with(['.', ' '])
}

#[test]
fn what_windows_allows() {
    for name in [
        "null.rs",
        "nul_shown.rs",
        "com.rs",
        "com10",
        "console.rs",
        ".gitignore",
    ] {
        assert!(allowed(name), "{name}");
    }
    for name in [
        "nul.rs",
        "NUL",
        "aux.tar.gz",
        "com1.md",
        "lpt9",
        "a:b",
        "a.",
        "a ",
        "what?",
    ] {
        assert!(!allowed(name), "{name}");
    }
}

#[test]
fn every_file_can_be_checked_out_on_windows() {
    let files = files();
    assert!(files.len() > 1000, "{} files", files.len());
    let bad: Vec<_> = files
        .iter()
        .filter(|path| !path.split('/').all(allowed))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
    let mut same: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for path in &files {
        same.entry(path.to_lowercase()).or_default().push(path);
    }
    same.retain(|_, paths| paths.len() > 1);
    assert!(same.is_empty(), "differ in case alone: {same:?}");
}
