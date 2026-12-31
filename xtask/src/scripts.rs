//! `xtask scripts`: runs `examples/scripts/*.sh` against the built
//! binary and compares each script's stdout with `name.expected`.
//!
//! Every script gets a fresh, short runtime directory (a socket path has
//! a length limit), an empty HOME with XDG directories of its own, so
//! that nothing is read from the reader's or written there, both removed
//! after it, its own process group so a timeout can kill the
//! server too, and is failed if it leaves a socket behind.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::{Options, built_binary, cargo};

const SCRIPTS_DIR: &str = "examples/scripts";

pub fn run(options: &Options) -> bool {
    let dir = options.root.join(SCRIPTS_DIR);
    let scripts = find_scripts(&dir);
    if scripts.is_empty() {
        println!("xtask: scripts: no scripts in {SCRIPTS_DIR}");
        return true;
    }
    let Some(bin) = binary(options) else {
        return false;
    };
    let bin_dir = bin.parent().unwrap_or(Path::new("."));
    let mut failed = 0;
    for (n, script) in scripts.iter().enumerate() {
        let name = script
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        match run_script(script, bin_dir, options.script_timeout, n) {
            Ok(()) => println!("xtask: scripts: {name} passed"),
            Err(why) => {
                failed += 1;
                println!("xtask: scripts: {name} FAILED: {why}");
            }
        }
    }
    println!(
        "xtask: scripts: {} of {} passed",
        scripts.len() - failed,
        scripts.len()
    );
    failed == 0
}

fn find_scripts(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut scripts: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "sh"))
        .collect();
    scripts.sort();
    scripts
}

/// The `pathlamp` binary: `--bin`, or a fresh debug build.
pub(crate) fn binary(options: &Options) -> Option<PathBuf> {
    if let Some(bin) = &options.bin {
        return Some(bin.clone());
    }
    if !cargo(options, &["build", "-p", "pathlamp"], true) {
        return None;
    }
    Some(built_binary(options, "debug"))
}

fn run_script(script: &Path, bin_dir: &Path, timeout: Duration, n: usize) -> Result<(), String> {
    let expected = fs::read_to_string(script.with_extension("expected"))
        .map_err(|e| format!("cannot read the expected file: {e}"))?;
    let runtime = std::env::temp_dir().join(format!("cs-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&runtime);
    fs::create_dir_all(&runtime).map_err(|e| e.to_string())?;
    let home = runtime.with_extension("home");
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let out_path = runtime.with_extension("out");
    let result = execute(script, bin_dir, timeout, &runtime, &home, &out_path).and_then(|()| {
        let actual = fs::read_to_string(&out_path).map_err(|e| e.to_string())?;
        if actual == expected {
            Ok(())
        } else {
            Err(format!(
                "output differs from the expected file\n{}",
                diff(&expected, &actual)
            ))
        }
    });
    let left = leftover_sockets(&runtime);
    let _ = fs::remove_dir_all(&runtime);
    remove_home(&home);
    let _ = fs::remove_file(&out_path);
    match (result, left) {
        (Ok(()), Some(left)) => Err(format!("left behind: {left}")),
        (result, _) => result,
    }
}

/// Removes a script's home. One that cannot be removed is named on
/// standard error, and the script's result stands; one that the script
/// removed itself is no news.
fn remove_home(home: &Path) {
    match fs::remove_dir_all(home) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            eprintln!("xtask: scripts: cannot remove {}: {e}", home.display());
        }
        _ => {}
    }
}

/// Runs the script in its own session, so the whole process
/// group can be killed on a timeout. Stdout goes to `out_path`.
fn execute(
    script: &Path,
    bin_dir: &Path,
    timeout: Duration,
    runtime: &Path,
    home: &Path,
    out_path: &Path,
) -> Result<(), String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let paths = std::iter::once(bin_dir.to_path_buf()).chain(std::env::split_paths(&path));
    let path = std::env::join_paths(paths).map_err(|e| e.to_string())?;
    let stdout = File::create(out_path).map_err(|e| e.to_string())?;
    let mut starter = session_starter(&path);
    let mut command = Command::new(starter.remove(0));
    crate::hostile_home::leave_the_pane(&mut command);
    crate::hostile_home::keep_the_toolchain(&mut command);
    let mut child = command
        .args(starter)
        .arg(script)
        .env("PATH", path)
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_RUNTIME_DIR", runtime)
        .env_remove("PATHLAMP_SOCKET")
        .env_remove("PATHLAMP_CONFIG")
        .env_remove("PATHLAMP")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("cannot start bash in a new session: {e}"))?;
    let give_up = Instant::now() + timeout;
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(format!("exited with {status}")),
            None if Instant::now() >= give_up => {
                // The child is the leader of its process group.
                let _ = Command::new("kill")
                    .args(["-KILL", "--", &format!("-{}", child.id())])
                    .status();
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("timed out after {}s", timeout.as_secs()));
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// The program and arguments that start `bash` in a new session (the
/// script follows). `setsid` where `path` has one; macOS has none, and
/// there perl (part of the system) calls `setsid(2)` and runs bash.
fn session_starter(path: &OsStr) -> Vec<String> {
    let has_setsid = std::env::split_paths(path).any(|dir| dir.join("setsid").is_file());
    if has_setsid {
        vec!["setsid".into(), "bash".into()]
    } else {
        [
            "perl",
            "-MPOSIX",
            "-e",
            "POSIX::setsid(); exec @ARGV",
            "bash",
        ]
        .map(String::from)
        .into()
    }
}

/// The first socket file still under the runtime directory, if any.
fn leftover_sockets(runtime: &Path) -> Option<String> {
    let entries = fs::read_dir(runtime.join("pathlamp")).ok()?;
    entries
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|name| name.ends_with(".sock"))
}

pub(crate) fn diff(expected: &str, actual: &str) -> String {
    let dir = std::env::temp_dir().join(format!("cs-diff-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let (a, b) = (dir.join("expected"), dir.join("actual"));
    let shown = match (fs::write(&a, expected), fs::write(&b, actual)) {
        (Ok(()), Ok(())) => Command::new("diff")
            .arg("-u")
            .args([&a, &b])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .ok(),
        _ => None,
    };
    let _ = fs::remove_dir_all(&dir);
    shown.unwrap_or_else(|| format!("expected:\n{expected}\nactual:\n{actual}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_setsid_starts_bash_under_it() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("setsid"), "").unwrap();
        let starter = session_starter(dir.path().as_os_str());
        assert_eq!(starter, ["setsid", "bash"]);
    }

    #[test]
    fn a_path_without_setsid_starts_bash_through_perl_in_a_new_session() {
        let dir = tempfile::tempdir().unwrap();
        let starter = session_starter(dir.path().as_os_str());
        assert_eq!(starter[0], "perl");
        assert!(starter.iter().any(|a| a.contains("POSIX::setsid")));
        assert_eq!(starter.last().unwrap(), "bash");
    }
}
