//! An unknown context, key or modifier in the `[keys]` tables says the
//! one meant when one is close.

use codeless_keymap::{load_user, parse};

fn accept(_: &str) -> Result<(), String> {
    Ok(())
}

fn issues(text: &str) -> Vec<(usize, String)> {
    load_user(text, &accept)
        .issues
        .into_iter()
        .map(|i| (i.line, i.message))
        .collect()
}

#[test]
fn a_misspelt_context_says_which_was_meant() {
    assert_eq!(
        issues("[keys.docment]\na = \"view.top\"\n"),
        [(
            1,
            "unknown key context `docment`; did you mean `document`?".to_owned()
        )]
    );
}

#[test]
fn a_context_with_nothing_close_says_no_more() {
    assert_eq!(
        issues("[keys.bogus]\na = \"view.top\"\n"),
        [(1, "unknown key context `bogus`".to_owned())]
    );
}

#[test]
fn a_misspelt_key_name_says_which_was_meant() {
    let found = issues("[keys.document]\n\n\"entr\" = \"view.top\"\n\"ctrl-pgu\" = \"view.top\"\n");
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].0, 3);
    assert!(
        found[0].1.contains("did you mean `enter`?"),
        "{}",
        found[0].1
    );
    assert_eq!(found[1].0, 4);
    assert!(
        found[1].1.contains("did you mean `pgup`?") || found[1].1.contains("did you mean `pgdn`?"),
        "{}",
        found[1].1
    );
}

#[test]
fn a_misspelt_modifier_says_which_was_meant() {
    let error = parse("contrl-j").unwrap_err();
    assert!(
        error.to_string().contains("did you mean `ctrl`?"),
        "{error}"
    );
}

#[test]
fn a_key_with_nothing_close_has_no_hint() {
    let error = parse("zzzzzz").unwrap_err();
    assert!(!error.to_string().contains("did you mean"), "{error}");
}
