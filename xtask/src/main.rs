//! Developer tasks. `cargo xtask ci` runs every quality gate.

mod fixtures;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: xtask <fmt|clippy|test|deny|scripts|ci> [--target <triple>] [--root <dir>]\n       xtask gen-large --bytes <N> [--out <path>]";

/// Sub-tasks in the order `ci` runs them.
const CI_ORDER: [&str; 5] = ["fmt", "clippy", "test", "deny", "scripts"];

struct Options {
    target: Option<String>,
    root: PathBuf,
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(task) = args.next() else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    if task == "gen-large" {
        return fixtures::run_gen_large(args);
    }
    let Some(options) = parse_options(args) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let result = match task.as_str() {
        "ci" => ci(&options),
        "fmt" | "clippy" | "test" | "deny" | "scripts" => run_named(&task, &options),
        _ => {
            eprintln!("unknown sub-command `{task}`\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(failed) => {
            eprintln!("xtask: {failed} failed");
            ExitCode::FAILURE
        }
    }
}

fn parse_options(mut args: impl Iterator<Item = String>) -> Option<Options> {
    let mut options = Options {
        target: None,
        root: Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()?
            .to_path_buf(),
    };
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--target" => options.target = Some(args.next()?),
            "--root" => options.root = PathBuf::from(args.next()?),
            _ => return None,
        }
    }
    Some(options)
}

fn ci(options: &Options) -> Result<(), String> {
    CI_ORDER
        .iter()
        .try_for_each(|name| run_named(name, options))
}

/// Runs one sub-task, announcing it first. `Err` carries the task name.
fn run_named(name: &str, options: &Options) -> Result<(), String> {
    println!("xtask: {name}");
    let ok = match name {
        "fmt" => cargo(options, &["fmt", "--check"], false),
        "clippy" => cargo(
            options,
            &["clippy", "--all-targets", "--", "-D", "warnings"],
            true,
        ),
        "test" => cargo(options, &["test", "--workspace"], true),
        "deny" => deny(options),
        _ => scripts(),
    };
    if ok { Ok(()) } else { Err(name.to_string()) }
}

/// Runs cargo in the workspace root. The target flag goes before any `--`.
fn cargo(options: &Options, args: &[&str], takes_target: bool) -> bool {
    let mut command = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    command.current_dir(&options.root);
    let split = args.iter().position(|a| *a == "--").unwrap_or(args.len());
    command.args(&args[..split]);
    if let (true, Some(target)) = (takes_target, &options.target) {
        command.args(["--target", target]);
    }
    command.args(&args[split..]);
    succeeded(&mut command)
}

// Until licence-policy adds deny.toml, `cargo deny` rejects every workspace
// crate under its default config, so skip when the file is absent.
fn deny(options: &Options) -> bool {
    if !options.root.join("deny.toml").exists() {
        println!("xtask: deny skipped: no deny.toml yet");
        return true;
    }
    cargo(options, &["deny", "check"], false)
}

fn scripts() -> bool {
    println!("xtask: scripts: no scripts yet");
    true
}

fn succeeded(command: &mut Command) -> bool {
    command.status().is_ok_and(|status| status.success())
}
