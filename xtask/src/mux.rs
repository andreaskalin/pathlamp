//! `xtask mux-smoke`: runs the ignored tests of
//! `crates/pathlamp/tests/mux_smoke.rs`, which drive pathlamp through
//! real tmux and zellij sessions. It first checks that both programs are
//! on `PATH` at the versions pinned here, the ones the CI job
//! `multiplexer-smoke` installs: their behaviour is version-sensitive,
//! so a bump is a visible change in this file and in
//! `.github/workflows/ci.yml`.
//! `--any-version` runs them with other versions, with a warning.

use std::process::Command;

use crate::{Options, cargo};

/// A program the smoke tests drive, and the version they are pinned to.
pub struct Pin {
    pub program: &'static str,
    /// The flag that prints `<program> <version>`.
    pub version_flag: &'static str,
    pub version: &'static str,
}

/// tmux as Debian 13 (trixie) ships it, in the job's `rust:1-trixie`;
/// zellij as on Andreas's remote (P71, question 8).
pub const PINS: [Pin; 2] = [
    Pin {
        program: "tmux",
        version_flag: "-V",
        version: "3.5a",
    },
    Pin {
        program: "zellij",
        version_flag: "--version",
        version: "0.45.1",
    },
];

/// The cargo arguments that run the smoke tests, and only them.
pub const TEST_ARGS: &[&str] = &[
    "test",
    "-p",
    "pathlamp",
    "--test",
    "mux_smoke",
    "--",
    "--ignored",
];

/// Checks one program from what its version flag printed (`None` when
/// it could not be run). `Ok` is the line to show, `Err` why the run
/// cannot go on; both name the program.
pub fn check(pin: &Pin, reported: Option<&str>, any_version: bool) -> Result<String, String> {
    let (program, pinned) = (pin.program, pin.version);
    let Some(reported) = reported else {
        return Err(format!(
            "{program} not found: mux-smoke needs {program} {pinned} on PATH"
        ));
    };
    let found = reported
        .trim()
        .strip_prefix(program)
        .and_then(|rest| rest.strip_prefix(' '))
        .unwrap_or(reported.trim());
    if found == pinned {
        Ok(format!("{program} {pinned}"))
    } else if any_version {
        Ok(format!(
            "{program} {found}, not the pinned {pinned}: run anyway (--any-version)"
        ))
    } else {
        Err(format!(
            "{program} is {found:?}, but mux-smoke is pinned to {program} {pinned} \
             (--any-version runs it anyway)"
        ))
    }
}

pub fn run(options: &Options) -> bool {
    println!("xtask: mux-smoke");
    let mut ready = true;
    for pin in &PINS {
        let reported = Command::new(pin.program)
            .arg(pin.version_flag)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
        match check(pin, reported.as_deref(), options.any_version) {
            Ok(line) => println!("xtask: mux-smoke: {line}"),
            Err(why) => {
                eprintln!("xtask: mux-smoke: {why}");
                ready = false;
            }
        }
    }
    ready && cargo(options, TEST_ARGS, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(program: &str) -> &'static Pin {
        PINS.iter().find(|p| p.program == program).unwrap()
    }

    #[test]
    fn the_pins_are_tmux_3_5a_and_zellij_0_45_1() {
        assert_eq!(
            (pin("tmux").version_flag, pin("tmux").version),
            ("-V", "3.5a")
        );
        assert_eq!(
            (pin("zellij").version_flag, pin("zellij").version),
            ("--version", "0.45.1")
        );
    }

    #[test]
    fn the_pinned_version_passes_and_is_shown() {
        assert_eq!(
            check(pin("tmux"), Some("tmux 3.5a\n"), false),
            Ok("tmux 3.5a".to_string())
        );
        assert_eq!(
            check(pin("zellij"), Some("zellij 0.45.1\n"), false),
            Ok("zellij 0.45.1".to_string())
        );
    }

    #[test]
    fn a_missing_program_fails_naming_it_and_its_pin() {
        let why = check(pin("zellij"), None, false).unwrap_err();
        assert!(why.contains("zellij"), "{why}");
        assert!(why.contains("0.45.1"), "{why}");
        assert!(why.contains("not found"), "{why}");
    }

    #[test]
    fn another_version_fails_naming_the_program_both_versions_and_the_way_out() {
        let why = check(pin("tmux"), Some("tmux 3.7c\n"), false).unwrap_err();
        for part in ["tmux", "3.7c", "3.5a", "--any-version"] {
            assert!(why.contains(part), "{part}: {why}");
        }
    }

    #[test]
    fn output_that_is_not_a_version_line_is_another_version() {
        let why = check(pin("tmux"), Some("usage: tmux\n"), false).unwrap_err();
        assert!(why.contains("3.5a"), "{why}");
    }

    #[test]
    fn any_version_lets_another_version_run_with_a_warning_but_not_a_missing_program() {
        let line = check(pin("tmux"), Some("tmux 3.7c\n"), true).unwrap();
        assert!(line.contains("3.7c") && line.contains("3.5a"), "{line}");
        assert!(check(pin("tmux"), None, true).is_err());
    }

    #[test]
    fn the_smoke_tests_run_ignored_from_their_own_test_binary() {
        assert_eq!(
            TEST_ARGS,
            [
                "test",
                "-p",
                "pathlamp",
                "--test",
                "mux_smoke",
                "--",
                "--ignored"
            ]
        );
    }
}
