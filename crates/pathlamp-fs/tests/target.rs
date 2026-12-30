//! What `target_of` writes, `resolve` reads back.

use std::path::{Path, PathBuf};

use pathlamp_fs::{LinePos, resolve, target_of};
use proptest::prelude::*;

/// An absolute directory that does not exist.
fn nowhere() -> PathBuf {
    std::path::absolute("/nonexistent-pathlamp").unwrap()
}

/// One name of a path, of what a target reads something into.
fn name() -> impl Strategy<Value = String> {
    let part = prop_oneof![
        "[a-zA-Z]",
        Just("#".to_owned()),
        Just("#L".to_owned()),
        Just("%".to_owned()),
        Just("%20".to_owned()),
        Just("%23".to_owned()),
        Just(":".to_owned()),
        Just(":8080".to_owned()),
        "[0-9]{1,3}",
        Just(" ".to_owned()),
        Just(".".to_owned()),
        Just("é".to_owned()),
        Just("\n".to_owned()),
        Just("\u{1b}".to_owned()),
    ];
    prop::collection::vec(part, 1..6)
        .prop_map(|parts| parts.concat())
        .prop_filter("a name", |name| name != "." && name != "..")
}

fn position() -> impl Strategy<Value = Option<LinePos>> {
    prop::option::of((1usize..100_000, 1usize..1000).prop_map(|(line, col)| LinePos { line, col }))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn a_target_is_resolved_to_the_path_and_the_position_it_was_written_for(
        names in prop::collection::vec(name(), 1..4),
        pos in position(),
    ) {
        let mut path = nowhere();
        path.extend(&names);
        let path = path.to_str().unwrap();
        let target = target_of(path, pos);
        prop_assert!(!target.chars().any(char::is_control), "{target:?}");

        let resolved = resolve(&target, &nowhere().join("list"), &nowhere());

        prop_assert_eq!(&resolved.path, Path::new(path), "{}", target);
        prop_assert_eq!(resolved.pos, pos, "{}", target);
        prop_assert_eq!(resolved.anchor, None, "{}", target);
    }

    #[test]
    fn a_relative_name_is_read_back_too(name in name(), pos in position()) {
        let target = target_of(&name, pos);
        let resolved = resolve(&target, &nowhere().join("list"), &nowhere());

        prop_assert_eq!(resolved.path, nowhere().join(&name), "{}", target);
        prop_assert_eq!(resolved.pos, pos, "{}", target);
        prop_assert_eq!(resolved.anchor, None, "{}", target);
    }
}

#[test]
fn an_ordinary_path_is_written_as_it_is() {
    let pos = Some(LinePos { line: 12, col: 5 });
    assert_eq!(target_of("/p/src/a.rs", pos), "/p/src/a.rs:12:5");
    assert_eq!(target_of("/p/src/a.rs", None), "/p/src/a.rs");
    assert_eq!(target_of("C:\\p\\a.rs", pos), "C:\\p\\a.rs:12:5");
    assert_eq!(
        target_of("/p/c#/100%/a:8080", None),
        "/p/c%23/100%25/a%3A8080"
    );
}
