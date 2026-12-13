//! The shipped profiles pass the lint with the keys of go to
//! definition, which `sym_definition_keys` demands.

use pathlamp_keymap::lint_shipped;

#[test]
fn the_shipped_profiles_still_pass_the_lint_with_the_new_keys() {
    let report = lint_shipped(&[]).unwrap();
    assert!(
        report.errors.is_empty(),
        "{}",
        report
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}
