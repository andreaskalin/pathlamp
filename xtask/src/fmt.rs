//! The format check: `rustfmt --check` over the files of every target of
//! the workspace, in parts.
//!
//! `cargo fmt -p <package>` hands rustfmt one path for each target on one
//! command line. Windows takes 32,767 characters there, and a package with
//! a test program to a file grows past that. So the paths are handed over
//! in runs of a bounded length, however many targets there are.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// The most characters of paths on one command line, each with its quotes
/// and a space.
pub(crate) const LINE: usize = 16_000;

/// One call of rustfmt.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Run {
    /// The Rust edition of all the files.
    pub(crate) edition: String,
    pub(crate) files: Vec<String>,
}

/// The runs that check the file of every target of the packages in
/// `metadata` (`cargo metadata --no-deps`), each with at most `line`
/// characters of paths, or with one path that is longer.
pub(crate) fn runs(metadata: &str, line: usize) -> Result<Vec<Run>, String> {
    let metadata: serde_json::Value =
        serde_json::from_str(metadata).map_err(|e| format!("cannot parse cargo metadata: {e}"))?;
    let packages = metadata["packages"]
        .as_array()
        .ok_or("metadata has no packages")?;
    // By file, so that a file of two targets is checked once.
    let mut files = BTreeMap::new();
    for package in packages {
        let targets = package["targets"]
            .as_array()
            .ok_or("a package in metadata has no targets")?;
        for target in targets {
            let file = target["src_path"]
                .as_str()
                .ok_or("a target in metadata has no src_path")?;
            let edition = target["edition"]
                .as_str()
                .ok_or("a target in metadata has no edition")?;
            files.insert(file, edition);
        }
    }
    let mut editions: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (file, edition) in files {
        editions.entry(edition).or_default().push(file);
    }
    let mut runs: Vec<Run> = Vec::new();
    for (edition, files) in editions {
        let mut length = 0;
        let mut run = Vec::new();
        for file in files {
            // The path in quotes, and a space.
            let more = file.chars().count() + 3;
            if !run.is_empty() && length + more > line {
                runs.push(Run {
                    edition: edition.to_string(),
                    files: std::mem::take(&mut run),
                });
                length = 0;
            }
            length += more;
            run.push(file.to_string());
        }
        runs.push(Run {
            edition: edition.to_string(),
            files: run,
        });
    }
    Ok(runs)
}

/// Whether every file of the workspace at `root` is formatted, checked in
/// runs of `line` characters of paths. Each run is made, also after one that
/// found something, so that all of it is shown at once.
pub(crate) fn check(root: &Path, line: usize) -> bool {
    let args = ["metadata", "--format-version", "1", "--no-deps"];
    let runs = match crate::licences::cargo_metadata(root, &args)
        .and_then(|metadata| runs(&metadata, line))
    {
        Ok(runs) => runs,
        Err(problem) => {
            eprintln!("{problem}");
            return false;
        }
    };
    // The one `cargo fmt` would call.
    let rustfmt = std::env::var_os("RUSTFMT").unwrap_or_else(|| "rustfmt".into());
    let mut formatted = true;
    for run in runs {
        let mut command = Command::new(&rustfmt);
        command
            .current_dir(root)
            .args(["--check", "--edition", &run.edition])
            .args(&run.files);
        // Not `all`, which stops at the first run that fails.
        formatted &= crate::succeeded(&mut command);
    }
    formatted
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// `cargo metadata` of packages with an edition and their files.
    fn metadata(packages: &[(&str, &[&str])]) -> String {
        let packages: Vec<_> = packages
            .iter()
            .enumerate()
            .map(|(n, (edition, files))| {
                let target = |file: &&str| json!({"src_path": file, "edition": edition});
                let targets: Vec<_> = files.iter().map(target).collect();
                json!({"name": format!("p{n}"), "edition": edition, "targets": targets})
            })
            .collect();
        json!({ "packages": packages }).to_string()
    }

    /// What a run puts on the command line: each path in quotes, and a space.
    fn length(run: &Run) -> usize {
        run.files.iter().map(|file| file.chars().count() + 3).sum()
    }

    fn files(runs: &[Run]) -> Vec<&str> {
        let files = runs.iter().flat_map(|run| &run.files);
        let mut files: Vec<_> = files.map(String::as_str).collect();
        files.sort_unstable();
        files
    }

    #[test]
    fn no_run_is_longer_than_the_line_and_every_file_is_in_one() {
        let names: Vec<String> = (0..500).map(|n| format!("/w/tests/t{n:03}.rs")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let metadata = metadata(&[("2024", &names[..450]), ("2024", &names[450..])]);
        for line in [20, 100, 1000, 9000] {
            let runs = runs(&metadata, line).unwrap();
            assert_eq!(files(&runs), names, "{line}");
            for run in &runs {
                assert!(length(run) <= line, "{line}: {run:?}");
            }
            // Not a run to a file either: each is as full as it can be.
            let fewest = names.len().div_ceil(line / 20);
            assert!(runs.len() <= fewest + 1, "{line}: {} runs", runs.len());
        }
    }

    #[test]
    fn a_path_longer_than_the_line_is_a_run_of_its_own() {
        let long = format!("/w/{}.rs", "x".repeat(80));
        let metadata = metadata(&[("2024", &["/w/a.rs", &long, "/w/b.rs"])]);
        let runs = runs(&metadata, 40).unwrap();
        assert_eq!(files(&runs), ["/w/a.rs", "/w/b.rs", &long]);
        let own = runs.iter().find(|run| run.files.contains(&long)).unwrap();
        assert_eq!(own.files.len(), 1);
    }

    #[test]
    fn a_run_has_files_of_one_edition() {
        let metadata = metadata(&[
            ("2021", &["/w/a.rs"]),
            ("2024", &["/w/b.rs", "/w/c.rs"]),
            ("2021", &["/w/d.rs"]),
        ]);
        let runs = runs(&metadata, 1000).unwrap();
        assert_eq!(files(&runs), ["/w/a.rs", "/w/b.rs", "/w/c.rs", "/w/d.rs"]);
        for run in &runs {
            let old = run
                .files
                .iter()
                .filter(|f| ["/w/a.rs", "/w/d.rs"].contains(&f.as_str()));
            let expected = if run.edition == "2021" {
                run.files.len()
            } else {
                0
            };
            assert_eq!(old.count(), expected, "{run:?}");
        }
    }

    /// Two targets of one file, as a library that is a binary too can have.
    #[test]
    fn a_file_of_two_targets_is_checked_once() {
        let metadata = metadata(&[("2024", &["/w/a.rs", "/w/b.rs", "/w/a.rs"])]);
        assert_eq!(
            files(&runs(&metadata, 1000).unwrap()),
            ["/w/a.rs", "/w/b.rs"]
        );
    }

    #[test]
    fn metadata_that_cannot_be_read_is_an_error() {
        for bad in ["", "{}", r#"{"packages": [{"name": "p"}]}"#] {
            assert!(runs(bad, 1000).is_err(), "{bad:?}");
        }
    }

    /// A workspace of its own.
    struct Workspace(tempfile::TempDir);

    impl Workspace {
        /// A package with a library that has a module, and five test
        /// programs; the file called `bad` is not formatted.
        fn new(bad: Option<&str>) -> Workspace {
            let dir = tempfile::Builder::new().prefix("xt-fmt").tempdir().unwrap();
            let root = dir.path();
            std::fs::create_dir_all(root.join("src")).unwrap();
            std::fs::create_dir_all(root.join("tests")).unwrap();
            let manifest = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n";
            std::fs::write(root.join("Cargo.toml"), manifest).unwrap();
            // Kept on one line by the configuration alone.
            std::fs::write(root.join("rustfmt.toml"), "max_width = 140\n").unwrap();
            let long = "a".repeat(110);
            let write = |file: &str, before: &str| {
                let name = file.rsplit('/').next().unwrap().trim_end_matches(".rs");
                let space = if bad == Some(file) { "   " } else { " " };
                let text = format!(
                    "{before}pub fn {name}_() ->{space}&'static str {{\n    \"{long}\"\n}}\n"
                );
                std::fs::write(root.join(file), text).unwrap();
            };
            write("src/lib.rs", "mod inner;\n\n");
            write("src/inner.rs", "");
            for n in 0..5 {
                write(&format!("tests/t{n}.rs"), "");
            }
            Workspace(dir)
        }
    }

    /// In whichever run its file is, and in a module that no target names.
    #[test]
    fn a_file_that_is_not_formatted_is_found_in_any_run() {
        for bad in [
            "src/lib.rs",
            "src/inner.rs",
            "tests/t0.rs",
            "tests/t2.rs",
            "tests/t4.rs",
        ] {
            let workspace = Workspace::new(Some(bad));
            for line in [1, LINE] {
                assert!(!check(workspace.0.path(), line), "{bad}, {line}");
            }
        }
    }

    #[test]
    fn a_workspace_that_is_formatted_by_its_own_configuration_passes() {
        let workspace = Workspace::new(None);
        for line in [1, LINE] {
            assert!(check(workspace.0.path(), line), "{line}");
        }
    }

    #[test]
    fn a_directory_that_is_no_workspace_does_not_pass() {
        assert!(!check(Path::new("/nowhere/at/all"), LINE));
    }

    /// The line leaves room for the program, its options and a deep
    /// checkout on Windows, which takes 32,767 characters.
    #[test]
    fn the_runs_of_this_workspace_are_within_the_line() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let args = ["metadata", "--format-version", "1", "--no-deps"];
        let metadata = crate::licences::cargo_metadata(root, &args).unwrap();
        let runs = runs(&metadata, LINE).unwrap();
        assert!(runs.len() > 2, "{} runs", runs.len());
        assert!(runs.iter().all(|run| length(run) <= LINE && LINE <= 20_000));
        let metadata: serde_json::Value = serde_json::from_str(&metadata).unwrap();
        let packages = metadata["packages"].as_array().unwrap().iter();
        let targets = packages.flat_map(|package| package["targets"].as_array().unwrap());
        let mut all: Vec<&str> = targets.map(|t| t["src_path"].as_str().unwrap()).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(files(&runs), all);
    }
}
