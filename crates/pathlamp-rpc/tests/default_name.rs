//! The session name made from a project folder: a pure function.

use std::path::Path;

use pathlamp_rpc::{DEFAULT_NAME_MAX, default_name, socket_path_in};
use proptest::prelude::*;

#[test]
fn a_folder_name_is_made_plain() {
    assert_eq!(default_name("my project"), "my-project");
    assert_eq!(default_name("pathlamp"), "pathlamp");
    assert_eq!(default_name("a.b_c-d"), "a.b_c-d");
    assert_eq!(default_name(".hidden"), "hidden");
    assert_eq!(default_name("-.-x"), "x");
    assert_eq!(default_name("x/y\\z\0"), "x-y-z-");
}

#[test]
fn letters_of_any_script_stay() {
    assert_eq!(default_name("åtgärder"), "åtgärder");
    assert_eq!(default_name("データ 2"), "データ-2");
    assert_eq!(default_name("ab åäö"), "ab-åäö");
    assert_eq!(default_name("åäö"), "åäö");
}

#[test]
fn composed_and_decomposed_forms_give_the_same_name() {
    let composed = "åtgärder ö";
    let decomposed = "a\u{30a}tga\u{308}rder o\u{308}";
    assert_eq!(default_name(composed), "åtgärder-ö");
    assert_eq!(default_name(decomposed), default_name(composed));
}

#[test]
fn a_mark_without_a_base_and_control_bidi_and_format_characters_become_a_dash() {
    assert_eq!(default_name("a\u{308}"), "ä");
    assert_eq!(default_name("q\u{308}y"), "q-y");
    for c in [
        '\u{1b}', '\u{7}', '\u{202e}', '\u{2066}', '\u{200b}', '\u{feff}', '\u{ad}',
    ] {
        assert_eq!(default_name(&format!("a{c}b")), "a-b", "{c:?}");
    }
    assert_eq!(default_name("a\u{20}\u{301}b"), "a--b");
}

#[test]
fn an_empty_or_dotted_name_is_pathlamp() {
    for folder in ["", ".", "..", "---", " ", "\u{1b}[31m"] {
        let name = default_name(folder);
        assert!(!name.is_empty(), "{folder:?}");
        assert!(socket_path_in(Path::new("/r"), &name).is_ok(), "{folder:?}");
    }
    assert_eq!(default_name(""), "pathlamp");
    assert_eq!(default_name(".."), "pathlamp");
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
        prop_assert!(socket_path_in(Path::new("/run/pathlamp"), &name).is_ok(), "{name:?}");
        prop_assert!(
            name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-')),
            "{name:?}"
        );
        prop_assert!(!name.starts_with(['.', '-']), "{name:?}");
        let len = name.chars().count();
        prop_assert!((1..=DEFAULT_NAME_MAX).contains(&len), "{name:?}");
        prop_assert_eq!(default_name(&name), name);
    }

    #[test]
    fn letters_of_any_script_are_kept_whole(folder in "[a-zåäöüéñ日本語ひらカ0-9]{1,32}") {
        prop_assert_eq!(default_name(&folder), folder);
    }

    #[test]
    fn composed_and_decomposed_spellings_agree(
        parts in proptest::collection::vec(
            prop::sample::select(vec![
                ("å", "a\u{30a}"), ("ä", "a\u{308}"), ("ö", "o\u{308}"),
                ("é", "e\u{301}"), ("ñ", "n\u{303}"), ("x", "x"), (" ", " "), ("-", "-"),
            ]),
            1..20,
        )
    ) {
        let composed: String = parts.iter().map(|(c, _)| *c).collect();
        let decomposed: String = parts.iter().map(|(_, d)| *d).collect();
        prop_assert_eq!(default_name(&decomposed), default_name(&composed));
    }

    #[test]
    fn a_plain_folder_name_is_kept(folder in "[A-Za-z0-9][A-Za-z0-9._-]{0,31}") {
        prop_assert_eq!(default_name(&folder), folder);
    }
}
