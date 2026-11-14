//! The program that opens a file with the system's association, and on
//! Windows the shell's `open` that takes its place.

use codeless_platform::clipboard::{Os, current_os};
use codeless_platform::spawn::{opener, opener_for, shell_execute_result};

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

#[test]
fn each_platform_has_its_opener() {
    assert_eq!(opener_for(Os::Unix), words(&["xdg-open"]));
    assert_eq!(opener_for(Os::MacOs), words(&["open"]));
}

#[test]
fn windows_has_no_opener_program_and_no_path_reaches_cmd() {
    assert!(
        opener_for(Os::Windows).is_empty(),
        "the shell's open (ShellExecuteW) opens the file: {:?}",
        opener_for(Os::Windows)
    );
}

#[test]
fn the_opener_is_the_one_of_this_build() {
    assert_eq!(opener(), opener_for(current_os()));
}

#[test]
fn a_return_value_above_32_is_success() {
    for returned in [33, 42, 1000, isize::MAX] {
        assert_eq!(shell_execute_result(returned), Ok(()), "{returned}");
    }
}

#[test]
fn a_return_value_of_32_or_less_names_the_reason_and_the_value() {
    let cases: &[(isize, &str)] = &[
        (0, "the system is out of memory or resources"),
        (2, "the file was not found"),
        (3, "the path was not found"),
        (5, "access to the file was denied"),
        (8, "there is not enough memory to open the file"),
        (
            11,
            "the program associated with this file is not a valid program",
        ),
        (
            26,
            "the file is in use by another program (a sharing violation)",
        ),
        (
            27,
            "the program association of this file is incomplete or invalid",
        ),
        (
            28,
            "the program associated with this file did not answer in time",
        ),
        (
            29,
            "the program associated with this file failed to open it",
        ),
        (30, "the program associated with this file is busy"),
        (31, "no program is associated with this file"),
        (32, "a library the associated program needs was not found"),
    ];
    for (returned, reason) in cases {
        assert_eq!(
            shell_execute_result(*returned),
            Err(format!("{reason} (ShellExecuteW returned {returned})")),
        );
    }
}

#[test]
fn an_undocumented_return_value_of_32_or_less_is_still_a_failure() {
    for returned in [1, 4, 7, 25, -1, isize::MIN] {
        assert_eq!(
            shell_execute_result(returned),
            Err(format!(
                "the shell could not open the file (ShellExecuteW returned {returned})"
            )),
        );
    }
}
