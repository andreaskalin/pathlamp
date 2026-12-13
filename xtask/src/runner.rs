//! The test runner of `test`, `ci` and `red`: builds every test
//! executable once (`cargo test --no-run`, the executables read from
//! cargo's JSON messages), runs them several at a time, each in its own
//! process, then runs the timing tests one at a time, and the doc tests.

use std::path::{Path, PathBuf};
use std::process::Command;

/// One test executable cargo built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestExe {
    pub package: String,
    /// The target's name, e.g. `search_budget` or `pathlamp_core`.
    pub target: String,
    /// The target's kind, e.g. `lib`, `bin` or `test`.
    pub kind: String,
    pub manifest_dir: PathBuf,
    pub executable: PathBuf,
}

/// The test executables in cargo's `--message-format=json` output.
pub fn executables(_json: &str) -> Vec<TestExe> {
    Vec::new()
}

/// Whether `exe` measures time and so runs alone, after the rest.
pub fn runs_alone(_exe: &TestExe) -> bool {
    false
}

/// How many executables run at once on `cpus` CPUs.
pub fn job_count(_cpus: usize) -> usize {
    1
}

/// The command that runs `exe` as `cargo test` would: in its package's
/// directory, with the package's variables, in the hostile home, and with
/// the temp directory variables pointed at `temp` where one is given.
pub fn exe_command(exe: &TestExe, _temp: Option<&Path>) -> Command {
    Command::new(&exe.executable)
}

/// One process the runner runs.
pub struct Job {
    pub name: String,
    pub command: Command,
}

/// What one job did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub name: String,
    pub success: bool,
    pub output: String,
}

/// Runs `parallel` `jobs` at a time, then `alone` one at a time, calling
/// `done` as each ends.
pub fn run(
    _parallel: Vec<Job>,
    _alone: Vec<Job>,
    _jobs: usize,
    _done: impl FnMut(&Finished),
) -> Vec<Finished> {
    Vec::new()
}

/// The closing report: `Ok` with a count when every job passed, `Err`
/// listing each failed job with its output.
pub fn summary(_finished: &[Finished]) -> Result<String, String> {
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/w";

    fn artifact(
        package_id: &str,
        manifest: &str,
        kind: &str,
        name: &str,
        test: bool,
        exe: Option<&str>,
    ) -> String {
        serde_json::json!({
            "reason": "compiler-artifact",
            "package_id": package_id,
            "manifest_path": manifest,
            "target": {"kind": [kind], "crate_types": [kind], "name": name, "src_path": "x.rs", "test": true},
            "profile": {"opt_level": "0", "test": test},
            "features": [],
            "filenames": [],
            "executable": exe,
            "fresh": true,
        })
        .to_string()
    }

    fn exe(package: &str, target: &str, kind: &str) -> TestExe {
        TestExe {
            package: package.into(),
            target: target.into(),
            kind: kind.into(),
            manifest_dir: PathBuf::from(format!("{ROOT}/crates/{package}")),
            executable: PathBuf::from(format!("{ROOT}/target/debug/deps/{target}-0")),
        }
    }

    #[test]
    fn the_test_executables_are_read_with_package_target_and_manifest_dir() {
        let json = [
            artifact(
                "path+file:///w/crates/pathlamp-core#0.3.0",
                "/w/crates/pathlamp-core/Cargo.toml",
                "lib",
                "pathlamp_core",
                true,
                Some("/w/target/debug/deps/pathlamp_core-0"),
            ),
            artifact(
                "path+file:///w/crates/pathlamp-core#0.3.0",
                "/w/crates/pathlamp-core/Cargo.toml",
                "test",
                "search_budget",
                true,
                Some("/w/target/debug/deps/search_budget-0"),
            ),
            r#"{"reason":"build-finished","success":true}"#.to_string(),
        ]
        .join("\n");
        assert_eq!(
            executables(&json),
            [
                TestExe {
                    executable: "/w/target/debug/deps/pathlamp_core-0".into(),
                    ..exe("pathlamp-core", "pathlamp_core", "lib")
                },
                TestExe {
                    executable: "/w/target/debug/deps/search_budget-0".into(),
                    ..exe("pathlamp-core", "search_budget", "test")
                },
            ]
        );
    }

    #[test]
    fn artifacts_that_are_no_test_executable_are_left_out() {
        let json = [
            // A library built for the tests to link, not a test.
            artifact(
                "path+file:///w/crates/a#0.1.0",
                "/w/crates/a/Cargo.toml",
                "lib",
                "a",
                false,
                None,
            ),
            // The binary an integration test runs (CARGO_BIN_EXE_*).
            artifact(
                "path+file:///w/crates/a#0.1.0",
                "/w/crates/a/Cargo.toml",
                "bin",
                "a",
                false,
                Some("/w/target/debug/a"),
            ),
            // A dependency.
            artifact(
                "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.0",
                "/home/u/.cargo/registry/src/serde-1.0.0/Cargo.toml",
                "lib",
                "serde",
                false,
                None,
            ),
            r#"{"reason":"compiler-message","message":{}}"#.to_string(),
            "not json at all".to_string(),
        ]
        .join("\n");
        assert_eq!(executables(&json), []);
    }

    #[test]
    fn the_package_name_comes_from_either_form_of_the_package_id() {
        let json = [
            // The name differs from the directory: `#name@version`.
            artifact(
                "path+file:///w/xtask-dir#xtask@0.3.0",
                "/w/xtask-dir/Cargo.toml",
                "bin",
                "xtask",
                true,
                Some("/w/x"),
            ),
            // The old form: `name version (source)`.
            artifact(
                "scratch 0.1.0 (path+file:///s)",
                "/s/Cargo.toml",
                "lib",
                "scratch",
                true,
                Some("/s/y"),
            ),
        ]
        .join("\n");
        let names: Vec<_> = executables(&json).into_iter().map(|e| e.package).collect();
        assert_eq!(names, ["xtask", "scratch"]);
    }

    #[test]
    fn an_executable_reported_twice_runs_once() {
        let one = artifact(
            "path+file:///w/a#0.1.0",
            "/w/a/Cargo.toml",
            "lib",
            "a",
            true,
            Some("/w/t/a-0"),
        );
        assert_eq!(executables(&format!("{one}\n{one}")).len(), 1);
    }

    #[test]
    fn budget_tests_and_the_named_timing_tests_run_alone() {
        for (package, target) in [
            ("pathlamp-core", "search_budget"),
            ("pathlamp", "startup_budget"),
            ("pathlamp-tui", "paste_search_budget"),
            ("pathlamp-search", "fuzzy_budget"),
            ("pathlamp-layout", "map_compact"),
            ("pathlamp-layout", "long_line_linear"),
        ] {
            assert!(
                runs_alone(&exe(package, target, "test")),
                "{package} {target}"
            );
        }
        for (package, target, kind) in [
            ("pathlamp-core", "pathlamp_core", "lib"),
            ("pathlamp-tui", "keys_feed_sequence", "test"),
            ("pathlamp-core", "map_compact", "test"),
            ("pathlamp-layout", "budget_notes", "test"),
        ] {
            assert!(
                !runs_alone(&exe(package, target, kind)),
                "{package} {target}"
            );
        }
    }

    #[test]
    fn the_job_count_is_a_quarter_of_the_cpus_and_at_least_two_where_there_are_two() {
        assert_eq!(job_count(30), 7);
        assert_eq!(job_count(32), 8);
        assert_eq!(job_count(8), 2);
        assert_eq!(job_count(4), 2);
        assert_eq!(job_count(2), 2);
        assert_eq!(job_count(1), 1);
        assert_eq!(job_count(0), 1);
    }

    fn env_of(command: &Command, name: &str) -> Option<String> {
        command
            .get_envs()
            .find(|(n, _)| *n == name)
            .and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn an_executable_runs_in_its_package_directory_with_the_package_variables() {
        let _turn = crate::hostile_home::TURN
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let temp = Path::new(ROOT).join("tmp");
        let command = exe_command(&exe("pathlamp-core", "search_budget", "test"), Some(&temp));
        crate::hostile_home::finish();
        let dir = format!("{ROOT}/crates/pathlamp-core");
        assert_eq!(
            command.get_program(),
            Path::new(ROOT).join("target/debug/deps/search_budget-0")
        );
        assert_eq!(command.get_current_dir(), Some(Path::new(&dir)));
        assert_eq!(
            env_of(&command, "CARGO_MANIFEST_DIR").as_deref(),
            Some(dir.as_str())
        );
        assert_eq!(
            env_of(&command, "CARGO_PKG_NAME").as_deref(),
            Some("pathlamp-core")
        );
        assert_eq!(
            env_of(&command, "CARGO_CRATE_NAME").as_deref(),
            Some("search_budget")
        );
        assert_eq!(env_of(&command, "TMPDIR").as_deref(), temp.to_str());
        assert!(
            env_of(&command, "XDG_STATE_HOME").is_some(),
            "the hostile home"
        );
        assert!(env_of(&command, "CARGO").is_some());
    }

    /// This test executable, which libtest runs: `--list` passes, an
    /// unknown option fails with a message.
    fn job(name: &str, pass: bool) -> Job {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.arg(if pass { "--list" } else { "--no-such-option" });
        Job {
            name: name.into(),
            command,
        }
    }

    #[test]
    fn every_job_runs_once_and_its_output_is_kept() {
        let parallel = (0..5).map(|i| job(&format!("p{i}"), true)).collect();
        let mut seen = Vec::new();
        let finished = run(parallel, vec![job("a", true)], 3, |f| {
            seen.push(f.name.clone())
        });
        let mut names: Vec<_> = finished.iter().map(|f| f.name.clone()).collect();
        names.sort();
        assert_eq!(names, ["a", "p0", "p1", "p2", "p3", "p4"]);
        assert_eq!(seen.len(), 6);
        assert!(finished.iter().all(|f| f.success));
        assert!(
            finished.iter().all(|f| f.output.contains(": test")),
            "{finished:?}"
        );
    }

    #[test]
    fn the_jobs_that_run_alone_start_after_every_other_has_ended() {
        let parallel = (0..4).map(|i| job(&format!("p{i}"), true)).collect();
        let alone = vec![job("a0", true), job("a1", true)];
        let mut order = Vec::new();
        run(parallel, alone, 4, |f| order.push(f.name.clone()));
        assert_eq!(order[4..], ["a0", "a1"], "{order:?}");
    }

    #[test]
    fn a_failing_job_is_reported_with_its_output_and_the_summary_fails() {
        let finished = run(
            vec![job("good", true), job("bad", false)],
            vec![],
            2,
            |_| {},
        );
        let bad = finished.iter().find(|f| f.name == "bad").unwrap();
        assert!(!bad.success);
        assert!(bad.output.contains("no-such-option"), "{}", bad.output);
        let err = summary(&finished).unwrap_err();
        assert!(err.contains("bad"), "{err}");
        assert!(err.contains("no-such-option"), "{err}");
        assert!(!err.contains("good"), "{err}");
    }

    #[test]
    fn a_job_that_cannot_start_fails() {
        let missing = Job {
            name: "missing".into(),
            command: Command::new(Path::new(ROOT).join("no-such-program")),
        };
        let finished = run(vec![missing], vec![], 1, |_| {});
        assert!(!finished[0].success);
        assert!(summary(&finished).is_err());
    }

    #[test]
    fn the_summary_of_passing_jobs_counts_them() {
        let finished: Vec<_> = (0..3)
            .map(|i| Finished {
                name: format!("t{i}"),
                success: true,
                output: String::new(),
            })
            .collect();
        let ok = summary(&finished).unwrap();
        assert!(ok.contains("3 of 3"), "{ok}");
    }
}
