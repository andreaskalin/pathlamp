//! The session name made from a project folder: a pure function.

use std::path::Path;

use codeless_rpc::{DEFAULT_NAME_MAX, default_name, socket_path_in};
use proptest::prelude::*;

#[test]
fn a_folder_name_is_made_plain() {
    assert_eq!(default_name("my project"), "my-project");
    assert_eq!(default_name("codeless"), "codeless");
    assert_eq!(default_name("a.b_c-d"), "a.b_c-d");
    assert_eq!(default_name(".hidden"), "hidden");
    assert_eq!(default_name("-.-x"), "x");
    assert_eq!(default_name("x/y\\z\0"), "x-y-z-");
    assert_eq!(default_name("åäö"), "codeless");
    assert_eq!(default_name("ab åäö"), "ab----");
}

#[test]
fn an_empty_or_dotted_name_is_codeless() {
    for folder in ["", ".", "..", "---", " ", "\u{1b}[31m"] {
        let name = default_name(folder);
        assert!(!name.is_empty(), "{folder:?}");
        assert!(socket_path_in(Path::new("/r"), &name).is_ok(), "{folder:?}");
    }
    assert_eq!(default_name(""), "codeless");
    assert_eq!(default_name(".."), "codeless");
}

#[test]
fn a_long_name_is_cut_at_32_characters() {
    let long = "a".repeat(100);
    assert_eq!(default_name(&long), "a".repeat(32));
}

proptest! {
    #[test]
    fn any_folder_name_gives_a_plain_short_session_name_that_is_its_own_default(
        folder in any::<String>()
    ) {
        let name = default_name(&folder);
        prop_assert!(socket_path_in(Path::new("/run/codeless"), &name).is_ok(), "{name:?}");
        prop_assert!(
            name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')),
            "{name:?}"
        );
        prop_assert!(!name.starts_with(['.', '-']), "{name:?}");
        let len = name.chars().count();
        prop_assert!((1..=DEFAULT_NAME_MAX).contains(&len), "{name:?}");
        prop_assert_eq!(default_name(&name), name);
    }

    #[test]
    fn a_plain_folder_name_is_kept(folder in "[A-Za-z0-9][A-Za-z0-9._-]{0,31}") {
        prop_assert_eq!(default_name(&folder), folder);
    }
}
