//! `xtask smoke`: runs the built `pathlamp` without a terminal, the way
//! the best-effort Windows job does (and Linux and macOS can): the
//! renderer, the transient core and the capabilities. Each step is one
//! invocation, with the exit status and a word of the output it must
//! have. The Windows job calls it after a build; it does not replace `ci`.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::{Options, scripts};

/// One invocation of the binary, and what it must answer.
#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    pub args: &'static [&'static str],
    /// The exit status it must end with.
    pub status: i32,
    /// What its output (standard output and error together) must contain.
    pub contains: &'static str,
}

/// The steps for this platform: those everywhere, and on Windows the
/// ones its criteria name (`clip.exe` is on every runner; with no
/// terminal entered `term.suspend` is 1006 there as everywhere).
pub fn steps(windows: bool) -> Vec<Step> {
    let mut steps = vec![
        Step {
            args: &["render", "README.md"],
            status: 0,
            contains: "pathlamp",
        },
        Step {
            args: &["run", "doc.outline", "path=README.md"],
            status: 0,
            contains: "\"headings\"",
        },
        Step {
            args: &["caps"],
            status: 0,
            contains: "color:",
        },
    ];
    if windows {
        steps.extend([
            Step {
                args: &["run", "clip.copy", "text=hi", "--set", "clipboard=native"],
                status: 0,
                contains: "",
            },
            Step {
                args: &["run", "term.suspend"],
                status: 1,
                contains: "1006",
            },
        ]);
    }
    steps
}

/// Whether `step` passed, from its exit `status` (`None`: ended by a
/// signal) and its `output`; the `Err` says what was wrong.
pub fn check(step: &Step, status: Option<i32>, output: &str) -> Result<(), String> {
    match status {
        Some(code) if code == step.status => {}
        Some(code) => {
            return Err(format!("exit status {code}, expected {}", step.status));
        }
        None => return Err("ended by a signal, no exit status".to_string()),
    }
    if output.contains(step.contains) {
        Ok(())
    } else {
        Err(format!("the output has no {:?}: {output}", step.contains))
    }
}

/// Runs every step of this platform against the binary (`--bin`, or a
/// fresh debug build), in the root, with no terminal on standard input.
pub fn run(options: &Options) -> bool {
    let Some(bin) = scripts::binary(options) else {
        return false;
    };
    let mut failed = 0;
    for step in steps(cfg!(windows)) {
        let label = step.args.join(" ");
        match execute(&bin, &options.root, &step) {
            Ok(()) => println!("xtask: smoke: {label} passed"),
            Err(why) => {
                failed += 1;
                println!("xtask: smoke: {label} FAILED: {why}");
            }
        }
    }
    failed == 0
}

fn execute(bin: &Path, root: &Path, step: &Step) -> Result<(), String> {
    let output = Command::new(bin)
        .args(step.args)
        .current_dir(root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run {}: {e}", bin.display()))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    check(step, output.status.code(), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(args: &[&str]) -> Step {
        let steps = steps(false);
        steps
            .into_iter()
            .find(|s| s.args == args)
            .unwrap_or_else(|| panic!("no step {args:?}"))
    }

    #[test]
    fn everywhere_it_renders_the_readme_outlines_it_and_prints_the_capabilities() {
        let all = steps(false);
        let args: Vec<_> = all.iter().map(|s| s.args).collect();
        assert_eq!(
            args,
            [
                &["render", "README.md"][..],
                &["run", "doc.outline", "path=README.md"],
                &["caps"],
            ]
        );
        assert!(all.iter().all(|s| s.status == 0));
        assert!(all.iter().all(|s| !s.contains.is_empty()));
    }

    #[test]
    fn on_windows_it_also_copies_with_clip_exe_and_suspends_with_no_terminal() {
        let all = steps(true);
        let copy = all
            .iter()
            .find(|s| s.args.starts_with(&["run", "clip.copy"]))
            .expect("a clip.copy step");
        assert_eq!(
            copy.args,
            ["run", "clip.copy", "text=hi", "--set", "clipboard=native"]
        );
        assert_eq!(copy.status, 0);
        let suspend = all
            .iter()
            .find(|s| s.args == ["run", "term.suspend"])
            .expect("a term.suspend step");
        assert_eq!(suspend.status, 1);
        assert!(suspend.contains.contains("1006"));
        assert_eq!(all.len(), steps(false).len() + 2);
    }

    #[test]
    fn a_step_passes_on_its_status_and_a_word_of_the_output() {
        let s = step(&["caps"]);
        assert_eq!(check(&s, Some(0), &format!("x {} y", s.contains)), Ok(()));
    }

    #[test]
    fn a_wrong_status_fails_naming_both() {
        let s = step(&["caps"]);
        let why = check(&s, Some(2), s.contains).unwrap_err();
        assert!(why.contains('2') && why.contains('0'), "{why}");
        let why = check(&s, None, s.contains).unwrap_err();
        assert!(why.contains("signal") || why.contains("status"), "{why}");
    }

    #[test]
    fn output_without_the_word_fails_naming_it() {
        let s = step(&["render", "README.md"]);
        let why = check(&s, Some(0), "").unwrap_err();
        assert!(why.contains(s.contains), "{why}");
    }
}
