//! What pathlamp adds to the environment of a program it starts is a
//! pure function of the operating system, the environment the program
//! inherits and the variables the call names (`spawn::added_env_on`).
//!
//! On Windows it is the variable that keeps `cmd` from looking in the
//! working directory for a program that a script calls by its bare name.
//! That `cmd` heeds it, and that every way to start a program has it, is
//! tested on Windows in `cmd_finds_its_own`.

use std::ffi::OsString;

use pathlamp_platform::clipboard::Os;
use pathlamp_platform::spawn::added_env_on;

/// The variable, as Windows documents it.
const VARIABLE: &str = "NoDefaultCurrentDirectoryInExePath";

/// What a program started on `os` gets when pathlamp's environment has
/// the variables `inherited` and the call names `env`.
fn added(os: Os, inherited: &[&str], env: &[(&str, Option<&str>)]) -> Vec<(OsString, OsString)> {
    let env: Vec<(OsString, Option<OsString>)> = env
        .iter()
        .map(|(name, value)| (name.into(), value.map(OsString::from)))
        .collect();
    // As the system's own lookup: only Windows ignores the case.
    let is_set = |name: &str| {
        inherited.iter().any(|set| match os {
            Os::Windows => set.eq_ignore_ascii_case(name),
            Os::Unix | Os::MacOs => *set == name,
        })
    };
    added_env_on(os, &is_set, &env)
}

/// The variable, set to `1`, and nothing else.
fn the_variable() -> Vec<(OsString, OsString)> {
    vec![(VARIABLE.into(), "1".into())]
}

#[test]
fn on_windows_a_program_is_told_not_to_look_in_the_working_directory() {
    assert_eq!(added(Os::Windows, &[], &[]), the_variable());
}

#[test]
fn off_windows_nothing_is_added() {
    for os in [Os::Unix, Os::MacOs] {
        assert_eq!(added(os, &[], &[]), [], "{os:?}");
        assert_eq!(
            added(os, &["PATH"], &[("PATHLAMP_SOCKET", Some("s"))]),
            [],
            "{os:?}"
        );
    }
}
