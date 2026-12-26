//! A test program that dies, or ends before libtest's result line, is
//! said to have done so: in one line that names the program, how it ended
//! and the tests that have no result. Runs the built xtask binary's
//! `test` and `stress` tasks against throwaway workspaces. Unix only: the
//! scratch programs end by signals.
#![cfg(unix)]

use std::fs;
use std::process::{Command, Output};
use std::sync::LazyLock;

/// A test that has ended, and been printed, when a later one dies.
const PASSES: &str = "#[test]\nfn a_passes_first() {}\n";

/// The test `name`, which runs `end` after `a_passes_first` has been
/// printed.
fn dying(name: &str, end: &str) -> String {
    format!(
        "#[test]\nfn {name}() {{\n    \
         std::thread::sleep(std::time::Duration::from_secs(1));\n    {end}\n}}\n"
    )
}

const ABORT: &str = "std::process::abort();";
/// A real fault: std's handler leaves a `SIGSEGV` sent by `kill` behind.
const SEGFAULT: &str = "unsafe { std::ptr::read_volatile(std::ptr::without_provenance::<u8>(8)) };";
const KILLED: &str = "std::process::Command::new(\"kill\")\
    .args([\"-9\", &std::process::id().to_string()]).status().unwrap();\n    \
    std::thread::sleep(std::time::Duration::from_secs(60));";
const OVERFLOW: &str = "fn down(n: u64) -> u64 {\n        \
    let frame = std::hint::black_box([n; 512]);\n        \
    if frame[0] == u64::MAX { 0 } else { down(n + 1) + frame[511] }\n    }\n    \
    std::hint::black_box(down(0));";
/// Registers a handler that aborts when the process exits, which is after
/// libtest has printed its result line.
const AT_EXIT: &str = "unsafe extern \"C\" {\n    \
    fn atexit(handler: extern \"C\" fn()) -> std::ffi::c_int;\n}\n\
    extern \"C\" fn die() {\n    std::process::abort();\n}\n\
    #[test]\nfn registers_an_exit_handler() {\n    \
    assert_eq!(unsafe { atexit(die) }, 0);\n}\n";
const FAILS: &str = "#[test]\nfn fails_plainly() {\n    assert_eq!(1 + 1, 3);\n}\n";

/// One test that aborts and twelve that have no result when it does.
fn thirteen_without_a_result() -> String {
    let waits: String = (0..12)
        .map(|i| {
            format!(
                "#[test]\nfn waits_{i:02}() {{\n    \
                 std::thread::sleep(std::time::Duration::from_secs(60));\n}}\n"
            )
        })
        .collect();
    format!("{}{waits}", dying("aborts_among_many", ABORT))
}

/// A workspace of one crate, `scratch`, with the integration tests
/// `programs`, each `(name, source)`.
fn scratch(programs: &[(&str, String)]) -> tempfile::TempDir {
    let tmp = tempfile::Builder::new()
        .prefix("xtask-died-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("tests")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(dir.join("src/lib.rs"), "").unwrap();
    for (name, source) in programs {
        fs::write(dir.join(format!("tests/{name}.rs")), source).unwrap();
    }
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args(["generate-lockfile", "--offline"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    tmp
}

/// Runs `xtask args` on a workspace of `programs`. Four test threads, so
/// that what a program has printed when it dies does not depend on the
/// machine.
fn xtask(programs: &[(&str, String)], args: &[&str]) -> Output {
    let workspace = scratch(programs);
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .arg("--root")
        .arg(workspace.path())
        .env("CARGO_TARGET_DIR", workspace.path().join("target"))
        .env("RUST_TEST_THREADS", "4")
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The one `xtask test` over every way a program can end.
static EVERY_END: LazyLock<String> = LazyLock::new(|| {
    let with = |name, end| format!("{PASSES}{}", dying(name, end));
    let out = xtask(
        &[
            ("dies_abort", with("calls_abort", ABORT)),
            ("dies_segv", with("reads_a_bad_address", SEGFAULT)),
            ("dies_kill", with("kills_itself", KILLED)),
            ("dies_overflow", with("recurses_for_ever", OVERFLOW)),
            (
                "leaves_zero",
                with("leaves_with_zero", "std::process::exit(0);"),
            ),
            (
                "leaves_three",
                with("leaves_with_three", "std::process::exit(3);"),
            ),
            (
                "leaves_like_libtest",
                with("leaves_with_101", "std::process::exit(101);"),
            ),
            ("dies_at_exit", AT_EXIT.to_string()),
            ("dies_among_many", thirteen_without_a_result()),
            ("plain_failure", format!("{PASSES}{FAILS}")),
        ],
        &["test"],
    );
    assert!(!out.status.success(), "{out:?}");
    text(&out)
});

/// The line of `output` that says `program` ended as `how`.
fn line_saying<'a>(output: &'a str, program: &str, how: &str) -> &'a str {
    output
        .lines()
        .find(|line| line.contains(program) && line.contains(how))
        .unwrap_or_else(|| panic!("no line says that {program} ended with {how}:\n{output}"))
}

/// `program` is said to have ended as `how` while `test` had no result,
/// and the test that had passed is not named with it.
fn assert_died(program: &str, how: &str, test: &str) {
    let line = line_saying(&EVERY_END, program, how);
    assert!(line.contains(test), "{line}");
    assert!(!line.contains("a_passes_first"), "{line}");
}

#[test]
fn an_abort_is_said_with_the_signal_and_the_test() {
    assert_died("dies_abort", "signal 6 (SIGABRT)", "calls_abort");
}

#[test]
fn a_segmentation_fault_is_said_with_the_signal_and_the_test() {
    assert_died("dies_segv", "signal 11 (SIGSEGV)", "reads_a_bad_address");
}

#[test]
fn a_kill_is_said_with_the_signal_and_the_test() {
    assert_died("dies_kill", "signal 9 (SIGKILL)", "kills_itself");
}

#[test]
fn a_stack_overflow_is_said_with_the_signal_and_the_test() {
    assert_died("dies_overflow", "signal 6 (SIGABRT)", "recurses_for_ever");
}

#[test]
fn an_exit_in_the_middle_is_said_with_the_status_and_the_test() {
    assert_died("leaves_three", "exit status 3", "leaves_with_three");
}

#[test]
fn the_status_of_a_failure_without_a_result_line_is_said() {
    assert_died("leaves_like_libtest", "exit status 101", "leaves_with_101");
}

#[test]
fn an_exit_with_status_zero_in_the_middle_fails_the_program() {
    assert_died("leaves_zero", "exit status 0", "leaves_with_zero");
    let summary = EVERY_END
        .lines()
        .find(|line| line.starts_with("xtask: test: ") && line.contains(" failed: "))
        .unwrap_or_else(|| panic!("{}", *EVERY_END));
    assert!(summary.contains("scratch leaves_zero (test)"), "{summary}");
}

#[test]
fn a_signal_after_the_result_line_is_said() {
    line_saying(&EVERY_END, "dies_at_exit", "signal 6 (SIGABRT)");
}

#[test]
fn at_most_ten_tests_are_named_and_the_rest_counted() {
    let line = line_saying(&EVERY_END, "dies_among_many", "signal 6 (SIGABRT)");
    let waiting = (0..12)
        .filter(|i| line.contains(&format!("waits_{i:02}")))
        .count();
    let named = waiting + usize::from(line.contains("aborts_among_many"));
    assert_eq!(named, 10, "{line}");
    assert!(line.contains("and 3 more"), "{line}");
}

/// A guard: passes before and after.
#[test]
fn a_program_that_fails_in_the_ordinary_way_prints_no_more_than_before() {
    let said: Vec<&str> = EVERY_END
        .lines()
        .filter(|line| line.contains("plain_failure") || line.contains("fails_plainly"))
        .filter(|line| line.contains("signal") || line.contains("exit status"))
        .collect();
    assert!(said.is_empty(), "{said:?}");
}

fn stress(program: &str, source: String) -> (bool, String) {
    let out = xtask(
        &[(program, source)],
        &["stress", "--runs", "1", "--packages", "scratch"],
    );
    (out.status.success(), text(&out))
}

#[test]
fn stress_says_how_a_test_program_died() {
    let source = format!("{PASSES}{}", dying("calls_abort", ABORT));
    let (success, output) = stress("dies_abort", source);
    assert!(!success, "{output}");
    let line = line_saying(&output, "dies_abort", "signal 6 (SIGABRT)");
    assert!(line.contains("calls_abort"), "{line}");
    assert!(!line.contains("a_passes_first"), "{line}");
}

#[test]
fn stress_fails_a_program_that_exits_with_status_zero_in_the_middle() {
    let source = format!(
        "{PASSES}{}",
        dying("leaves_with_zero", "std::process::exit(0);")
    );
    let (success, output) = stress("leaves_zero", source);
    assert!(!success, "{output}");
    assert!(output.contains("0 of 1 runs passed"), "{output}");
    let line = line_saying(&output, "leaves_zero", "exit status 0");
    assert!(line.contains("leaves_with_zero"), "{line}");
}
