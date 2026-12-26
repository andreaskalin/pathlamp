//! What is said of a test program that dies.

use std::collections::HashSet;

/// How a program ended: its status `code`, or, where it has none, the
/// signal that `shown`, the status as the standard library prints it,
/// names.
fn how(code: Option<i32>, shown: &str) -> String {
    match code {
        Some(code) => format!("exit status {code}"),
        None => shown
            .trim_end_matches(" (core dumped)")
            .replacen("signal: ", "signal ", 1),
    }
}

/// How a program ended, as a sentence goes on: `ended with exit status
/// 3`, `ended by signal 6 (SIGABRT)`.
pub fn ended(code: Option<i32>, shown: &str) -> String {
    let by = if code.is_some() { "with" } else { "by" };
    format!("ended {by} {}", how(code, shown))
}

/// The test that a line of libtest's output gives the result of.
fn result_of(line: &str) -> Option<&str> {
    let (name, result) = line.strip_prefix("test ")?.split_once(" ... ")?;
    let known = result == "ok" || result == "FAILED" || result.starts_with("ignored");
    known.then(|| name.strip_suffix(" - should panic").unwrap_or(name))
}

/// The first ten `names`, and how many more there are.
fn first_ten(names: &[String]) -> String {
    let named = names[..names.len().min(10)].join(", ");
    match names.len().saturating_sub(10) {
        0 => named,
        more => format!("{named} and {more} more"),
    }
}

/// The names in what a test program prints for `--list`.
pub fn listed_names(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            line.strip_suffix(": test")
                .or_else(|| line.strip_suffix(": bench"))
        })
        .map(String::from)
        .collect()
}

/// The line about `program`, a test program that ended with `code` and
/// `shown` (see [`how`]) and printed `stdout`; `None` where it ended as
/// libtest ends.
pub fn judge(
    program: &str,
    code: Option<i32>,
    shown: &str,
    stdout: &str,
    listed: impl FnOnce() -> Result<Vec<String>, String>,
) -> Option<String> {
    let reported = stdout.lines().any(|line| line.starts_with("test result: "));
    if reported && code.is_some() {
        return None;
    }
    let ended = ended(code, shown);
    if reported {
        return Some(format!("{program} {ended}; every test had its result"));
    }
    let done: HashSet<&str> = stdout.lines().filter_map(result_of).collect();
    let tests = match listed() {
        Ok(mut without) => {
            without.retain(|name| !done.contains(name.as_str()));
            if without.is_empty() {
                ", before libtest's result line; every test had its result".to_string()
            } else {
                format!("; no result line for: {}", first_ten(&without))
            }
        }
        Err(why) => format!(
            ", before libtest's result line; which tests have no result is not known, \
             as --list of it failed: {why}"
        ),
    };
    Some(format!("{program} {ended}{tests}"))
}

/// The line about `program`, which is not a test program that libtest
/// runs (the doc tests: rustdoc runs them, and says why where they do
/// not compile): only a signal is said of it.
pub fn judge_other(program: &str, code: Option<i32>, shown: &str) -> Option<String> {
    code.is_none()
        .then(|| format!("{program} {}", ended(code, shown)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_code_is_an_exit_status() {
        assert_eq!(how(Some(3), "exit status: 3"), "exit status 3");
    }

    #[test]
    fn without_a_code_the_signal_is_named() {
        assert_eq!(
            how(None, "signal: 6 (SIGABRT) (core dumped)"),
            "signal 6 (SIGABRT)"
        );
        assert_eq!(how(None, "signal: 9 (SIGKILL)"), "signal 9 (SIGKILL)");
    }

    const FAILED_RUN: &str = "running 1 test\ntest a ... FAILED\n\n\
        test result: FAILED. 0 passed; 1 failed\n";

    #[test]
    fn a_program_that_fails_and_prints_its_result_line_is_not_spoken_of() {
        let said = judge(
            "p",
            Some(101),
            "exit status: 101",
            FAILED_RUN,
            listed(&["a"]),
        );
        assert_eq!(said, None);
    }

    fn listed(names: &[&str]) -> impl FnOnce() -> Result<Vec<String>, String> {
        let names = names.iter().map(ToString::to_string).collect();
        move || Ok(names)
    }

    #[test]
    fn a_program_without_a_result_line_is_said_with_the_tests_without_a_result() {
        let stdout = "running 4 tests\ntest a ... ok\ntest b - should panic ... ok\n\
            test c ... FAILED\ntest d ... ";
        let said = judge("p", Some(3), "", stdout, listed(&["a", "b", "c", "d", "e"]));
        assert_eq!(
            said.as_deref(),
            Some("p ended with exit status 3; no result line for: d, e")
        );
    }

    #[test]
    fn ten_tests_are_named_and_the_rest_counted() {
        let names: Vec<String> = (0..13).map(|i| format!("t{i}")).collect();
        let said = judge("p", None, "signal: 6 (SIGABRT)", "", || Ok(names)).unwrap();
        assert_eq!(
            said,
            "p ended by signal 6 (SIGABRT); no result line for: \
             t0, t1, t2, t3, t4, t5, t6, t7, t8, t9 and 3 more"
        );
    }

    #[test]
    fn a_signal_after_the_result_line_is_said_without_looking_for_names() {
        let said = judge("p", None, "signal: 6 (SIGABRT)", FAILED_RUN, || {
            unreachable!("the result line says that every test ran")
        });
        assert_eq!(
            said.as_deref(),
            Some("p ended by signal 6 (SIGABRT); every test had its result")
        );
    }

    #[test]
    fn a_program_that_ends_between_the_last_result_and_the_result_line_is_said() {
        let said = judge("p", Some(0), "", "test a ... ok\n", listed(&["a"]));
        assert_eq!(
            said.as_deref(),
            Some(
                "p ended with exit status 0, before libtest's result line; every test had its result"
            )
        );
    }

    #[test]
    fn where_the_tests_cannot_be_listed_that_is_said_and_no_more() {
        let said = judge("p", Some(3), "", "test a ... ok\n", || {
            Err("it was ended by signal 6".to_string())
        });
        assert_eq!(
            said.as_deref(),
            Some(
                "p ended with exit status 3, before libtest's result line; which tests \
                 have no result is not known, as --list of it failed: it was ended by signal 6"
            )
        );
    }

    #[test]
    fn of_what_is_no_libtest_program_only_a_signal_is_said() {
        assert_eq!(
            judge_other("doc tests", Some(101), "exit status: 101"),
            None
        );
        assert_eq!(
            judge_other("doc tests", None, "signal: 9 (SIGKILL)").as_deref(),
            Some("doc tests ended by signal 9 (SIGKILL)")
        );
    }

    #[test]
    fn the_names_are_read_from_what_list_prints() {
        let list = "a: test\nm::b - c: test\nd: bench\n\n2 tests, 1 benchmark\n";
        assert_eq!(listed_names(list), ["a", "m::b - c", "d"]);
    }
}
