//! `xtask scripts`: runs `examples/scripts/*.sh` against the built
//! binary and compares each script's stdout with `name.expected`.
//!
//! Every script gets a fresh, short runtime directory (a socket path has
//! a length limit), its own process group so a timeout can kill the
//! server too, and is failed if it leaves a socket behind.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::{Options, cargo};

const SCRIPTS_DIR: &str = "examples/scripts";

/// Printed with every report: the `--wait` script needs a command that
/// starts a job, and none is shipped yet.
const PENDING: &str = "the job script (--wait) is pending: it arrives with search 2 (tree-search)";

pub fn run(options: &Options) -> bool {
    let dir = options.root.join(SCRIPTS_DIR);
    let scripts = find_scripts(&dir);
    if scripts.is_empty() {
        println!("xtask: scripts: no scripts in {SCRIPTS_DIR}");
        println!("xtask: scripts: {PENDING}");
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
    println!("xtask: scripts: {PENDING}");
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

/// The `codeless` binary: `--bin`, or a fresh debug build.
fn binary(options: &Options) -> Option<PathBuf> {
    if let Some(bin) = &options.bin {
        return Some(bin.clone());
    }
    if !cargo(options, &["build", "-p", "codeless"], true) {
        return None;
    }
    let target_dir =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
    let mut path = options.root.join(target_dir);
    if let Some(triple) = &options.target {
        path.push(triple);
    }
    path.extend(["debug", "codeless"]);
    Some(path)
}

fn run_script(script: &Path, bin_dir: &Path, timeout: Duration, n: usize) -> Result<(), String> {
    let expected = fs::read_to_string(script.with_extension("expected"))
        .map_err(|e| format!("cannot read the expected file: {e}"))?;
    let runtime = std::env::temp_dir().join(format!("cs-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&runtime);
    fs::create_dir_all(&runtime).map_err(|e| e.to_string())?;
    let out_path = runtime.with_extension("out");
    let result = execute(script, bin_dir, timeout, &runtime, &out_path).and_then(|()| {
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
    let _ = fs::remove_file(&out_path);
    match (result, left) {
        (Ok(()), Some(left)) => Err(format!("left behind: {left}")),
        (result, _) => result,
    }
}

/// Runs the script in its own session (`setsid`), so the whole process
/// group can be killed on a timeout. Stdout goes to `out_path`.
fn execute(
    script: &Path,
    bin_dir: &Path,
    timeout: Duration,
    runtime: &Path,
    out_path: &Path,
) -> Result<(), String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let paths = std::iter::once(bin_dir.to_path_buf()).chain(std::env::split_paths(&path));
    let path = std::env::join_paths(paths).map_err(|e| e.to_string())?;
    let stdout = File::create(out_path).map_err(|e| e.to_string())?;
    let mut child = Command::new("setsid")
        .arg("bash")
        .arg(script)
        .env("PATH", path)
        .env("XDG_RUNTIME_DIR", runtime)
        .env_remove("CODELESS_SOCKET")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("cannot start bash under setsid: {e}"))?;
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

/// The first socket file still under the runtime directory, if any.
fn leftover_sockets(runtime: &Path) -> Option<String> {
    let entries = fs::read_dir(runtime.join("codeless")).ok()?;
    entries
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|name| name.ends_with(".sock"))
}

fn diff(expected: &str, actual: &str) -> String {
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
