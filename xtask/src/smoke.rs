//! `xtask smoke`: runs the built `pathlamp` without a terminal, the way
//! the best-effort Windows job does (and Linux and macOS can): the
//! renderer, the transient core and the capabilities. Each step is one
//! invocation, with the exit status and a word of the output it must
//! have. The Windows job calls it after a build; it does not replace `ci`.
//! Each run of the binary gets an empty `APPDATA`, so that no
//! configuration of the machine's own is read on Windows.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::busy::retry_busy;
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

/// The server part of the smoke test, on Windows where the command API
/// travels over a named pipe: `pathlamp serve` runs in the background
/// while `ctl` steps run against it, and it must exit as `exit` says.
#[derive(Debug, PartialEq, Eq)]
pub struct ServerPlan {
    /// The arguments of the `pathlamp` that serves.
    pub serve: &'static [&'static str],
    /// The `ctl` invocations, in order, while it serves.
    pub ctl: Vec<Step>,
    /// The exit status the server must end with once the last step has
    /// closed the session.
    pub exit: i32,
}

/// The server plan for this platform: none, except on Windows. There
/// the session is renamed, and then served under its new name only, and
/// listed by its pipe, under this user's prefix; the listing is JSON,
/// whose backslashes are doubled.
pub fn server_plan(windows: bool) -> Option<ServerPlan> {
    windows.then(|| ServerPlan {
        serve: &[
            "serve",
            "--headless",
            "--session",
            "smoke",
            "--size",
            "80x24",
        ],
        ctl: vec![
            Step {
                args: &["ctl", "--session", "smoke", "rpc.ping"],
                status: 0,
                contains: "",
            },
            Step {
                args: &["ctl", "--session", "smoke", "session.rename", "name=smoke2"],
                status: 0,
                contains: "",
            },
            Step {
                args: &["ctl", "--session", "smoke2", "rpc.ping"],
                status: 0,
                contains: "",
            },
            // The old name is served no more.
            Step {
                args: &["ctl", "--session", "smoke", "rpc.ping"],
                status: 3,
                contains: "no session found",
            },
            Step {
                args: &["ctl", "--session", "smoke2", "session.list"],
                status: 0,
                contains: r"pipe\\pathlamp-",
            },
            Step {
                args: &["ctl", "--session", "smoke2", "session.close"],
                status: 0,
                contains: "",
            },
        ],
        exit: 0,
    })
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
    let appdata = match tempfile::tempdir() {
        Ok(dir) => dir,
        Err(why) => {
            println!("xtask: smoke: cannot make a temporary directory: {why}");
            return false;
        }
    };
    let mut failed = 0;
    for step in steps(cfg!(windows)) {
        let label = step.args.join(" ");
        match execute(&bin, &options.root, appdata.path(), &step) {
            Ok(()) => println!("xtask: smoke: {label} passed"),
            Err(why) => {
                failed += 1;
                println!("xtask: smoke: {label} FAILED: {why}");
            }
        }
    }
    if let Some(plan) = server_plan(cfg!(windows)) {
        let label = plan.serve.join(" ");
        match serve(&bin, &options.root, appdata.path(), &plan) {
            Ok(()) => println!("xtask: smoke: {label} passed"),
            Err(why) => {
                failed += 1;
                println!("xtask: smoke: {label} FAILED: {why}");
            }
        }
    }
    failed == 0
}

/// How long the server has to start answering, and to exit once its
/// session is closed.
const SERVER_TIMEOUT: Duration = Duration::from_secs(20);

/// Runs `plan`: starts the server, runs its `ctl` steps (the first
/// again until it passes, while the server starts), then waits for the
/// server to exit. A server still running when a step fails or the
/// time is up is killed. On a failure the server's output (standard
/// output and error) is part of the error.
fn serve(bin: &Path, root: &Path, appdata: &Path, plan: &ServerPlan) -> Result<(), String> {
    let mut server = retry_busy(|| {
        pathlamp(bin, root, appdata)
            .args(plan.serve)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    })
    .map_err(|e| format!("cannot run {}: {e}", bin.display()))?;
    let output = [collect(server.stdout.take()), collect(server.stderr.take())];
    let outcome = serve_steps(bin, root, appdata, plan, &mut server);
    if outcome.is_err() {
        let _ = server.kill();
    }
    let _ = server.wait();
    outcome.map_err(|why| {
        let [stdout, stderr] = output.map(|reader| reader.join().unwrap_or_default());
        format!(
            "{why}\n--- server stdout:\n{}\n--- server stderr:\n{}",
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        )
    })
}

/// Reads all of `pipe` on a thread of its own, so that a server writing
/// much never blocks on a full pipe.
fn collect(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

fn serve_steps(
    bin: &Path,
    root: &Path,
    appdata: &Path,
    plan: &ServerPlan,
    server: &mut Child,
) -> Result<(), String> {
    let deadline = Instant::now() + SERVER_TIMEOUT;
    for (index, step) in plan.ctl.iter().enumerate() {
        let label = step.args.join(" ");
        loop {
            match execute(bin, root, appdata, step) {
                Ok(()) => break,
                Err(why) if index > 0 || Instant::now() >= deadline => {
                    return Err(format!("{label}: {why}"));
                }
                Err(_) => {}
            }
            if let Some(status) = server.try_wait().map_err(|e| e.to_string())? {
                return Err(format!("the server ended before {label}: {status}"));
            }
            thread::sleep(Duration::from_millis(100));
        }
        println!("xtask: smoke: {label} passed");
    }
    let deadline = Instant::now() + SERVER_TIMEOUT;
    loop {
        if let Some(status) = server.try_wait().map_err(|e| e.to_string())? {
            return match status.code() {
                Some(code) if code == plan.exit => Ok(()),
                _ => Err(format!(
                    "the server ended with {status}, expected {}",
                    plan.exit
                )),
            };
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "the server did not exit within {}s",
                SERVER_TIMEOUT.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// The binary `bin`, to be run in `root` with no terminal on standard
/// input and no name of a pane.
fn pathlamp(bin: &Path, root: &Path, appdata: &Path) -> Command {
    let mut command = Command::new(bin);
    crate::hostile_home::leave_the_pane(&mut command);
    command
        .current_dir(root)
        .env("APPDATA", appdata)
        .stdin(Stdio::null());
    command
}

fn execute(bin: &Path, root: &Path, appdata: &Path, step: &Step) -> Result<(), String> {
    let output = retry_busy(|| pathlamp(bin, root, appdata).args(step.args).output())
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
    fn the_program_gets_no_name_of_a_pane() {
        crate::hostile_home::assert_leaves_the_pane(
            "smoke::tests::the_program_gets_no_name_of_a_pane",
            || pathlamp(Path::new("pathlamp"), Path::new("."), Path::new(".")),
        );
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
    fn on_windows_it_serves_headless_pings_lists_the_pipe_and_closes_the_session() {
        let plan = server_plan(true).expect("a server plan on Windows");
        assert_eq!(
            plan.serve,
            [
                "serve",
                "--headless",
                "--session",
                "smoke",
                "--size",
                "80x24"
            ]
        );
        let args: Vec<_> = plan.ctl.iter().map(|s| s.args).collect();
        assert_eq!(
            args,
            [
                &["ctl", "--session", "smoke", "rpc.ping"][..],
                &["ctl", "--session", "smoke", "session.rename", "name=smoke2"],
                &["ctl", "--session", "smoke2", "rpc.ping"],
                &["ctl", "--session", "smoke", "rpc.ping"],
                &["ctl", "--session", "smoke2", "session.list"],
                &["ctl", "--session", "smoke2", "session.close"],
            ]
        );
        // The old name is refused after the rename: ctl exits 3, "no
        // session found". Every other step succeeds.
        for (index, step) in plan.ctl.iter().enumerate() {
            if index == 3 {
                assert_eq!(step.status, 3);
                assert!(step.contains.contains("no session found"));
            } else {
                assert_eq!(step.status, 0, "step {index}");
            }
        }
        // The listing names the pipe, under this user's prefix. The
        // output is JSON, whose backslashes are doubled, so the word is
        // not asserted with them.
        let listed = plan.ctl[4].contains;
        assert!(
            listed.contains("pipe") && listed.ends_with("pathlamp-"),
            "{listed:?}"
        );
        assert_eq!(plan.exit, 0);
    }

    #[test]
    fn elsewhere_there_is_no_server_plan() {
        assert_eq!(server_plan(false), None);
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
