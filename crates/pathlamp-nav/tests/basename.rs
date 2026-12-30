//! Bare file names: the suffix match of a name over the project's file
//! list, the cut of a target into path and position, and the encoding
//! of a walked path as a target. Pure.

use pathlamp_fs::{LinePos, target_of};
use pathlamp_nav::{encode_path, is_external_url, split_position, suffix_matches};
use proptest::prelude::*;

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn a_name_matches_the_file_that_ends_with_it_as_a_path() {
    let list = files(&["README.md", "docs/command-api.md", "docs/architecture.md"]);
    assert_eq!(
        suffix_matches("command-api.md", &list),
        ["docs/command-api.md"]
    );
}

#[test]
fn a_name_equal_to_a_whole_path_matches_it() {
    let list = files(&["docs/command-api.md"]);
    assert_eq!(
        suffix_matches("docs/command-api.md", &list),
        ["docs/command-api.md"]
    );
}

#[test]
fn a_name_with_a_directory_part_matches_deeper_files() {
    let list = files(&["crates/core/src/commands/doc.rs", "crates/core/src/doc.rs"]);
    assert_eq!(
        suffix_matches("commands/doc.rs", &list),
        ["crates/core/src/commands/doc.rs"]
    );
}

#[test]
fn a_name_is_not_matched_inside_a_file_name() {
    let list = files(&["docs/command-api.md", "api.md.bak", "docs/xapi.md"]);
    assert!(suffix_matches("api.md", &list).is_empty());
}

#[test]
fn several_matches_come_in_the_order_of_the_list() {
    let list = files(&["README.md", "a/README.md", "b/c/README.md", "b/README.txt"]);
    assert_eq!(
        suffix_matches("README.md", &list),
        ["README.md", "a/README.md", "b/c/README.md"]
    );
}

#[test]
fn no_file_means_no_match() {
    assert!(suffix_matches("x.md", &files(&["a.md"])).is_empty());
    assert!(suffix_matches("x.md", &[]).is_empty());
}

#[test]
fn a_leading_dot_slash_is_ignored() {
    let list = files(&["docs/a.md"]);
    assert_eq!(suffix_matches("./a.md", &list), ["docs/a.md"]);
}

#[test]
fn an_absolute_name_or_one_going_up_names_nothing() {
    let list = files(&["docs/a.md", "a.md"]);
    assert!(suffix_matches("/docs/a.md", &list).is_empty());
    assert!(suffix_matches("../a.md", &list).is_empty());
    assert!(suffix_matches("docs/../a.md", &list).is_empty());
    assert!(suffix_matches("", &list).is_empty());
}

#[test]
fn a_name_with_a_control_character_names_nothing() {
    let list = files(&["docs/a\u{1b}.md"]);
    assert!(suffix_matches("a\u{1b}.md", &list).is_empty());
}

#[test]
fn a_target_is_cut_into_path_and_position() {
    assert_eq!(split_position("README.md"), ("README.md", ""));
    assert_eq!(split_position("README.md:7"), ("README.md", ":7"));
    assert_eq!(split_position("a/README.md:7:3"), ("a/README.md", ":7:3"));
    assert_eq!(split_position("v1.2"), ("v1.2", ""));
}

#[test]
fn a_walked_path_is_encoded_for_a_target() {
    assert_eq!(encode_path("docs/a.md"), "docs/a.md");
    assert_eq!(encode_path("100%.md"), "100%25.md");
    assert_eq!(encode_path("a\nb.md"), "a%0Ab.md");
    assert_eq!(encode_path("a\u{1b}[2Jb.md"), "a%1B[2Jb.md");
    assert_eq!(encode_path("a\u{7f}.md"), "a%7F.md");
    assert_eq!(encode_path("ä.md"), "ä.md");
}

proptest! {
    #[test]
    fn every_match_is_the_name_or_ends_with_a_slash_and_it(
        name in "[a-c./]{1,8}",
        list in proptest::collection::vec("[a-c./]{1,12}", 0..8),
    ) {
        for found in suffix_matches(&name, &list) {
            prop_assert!(list.contains(&found));
            let name = name.strip_prefix("./").unwrap_or(&name);
            let tail = format!("/{name}");
            prop_assert!(found == name || found.ends_with(&tail));
        }
    }

    #[test]
    fn a_file_in_a_directory_is_matched_by_its_own_name(
        dir in "[a-c]{1,4}(/[a-c]{1,4}){0,2}",
        file in "[a-c]{1,4}\\.[a-c]{1,3}",
    ) {
        let path = format!("{dir}/{file}");
        let list = vec![path.clone()];
        prop_assert_eq!(suffix_matches(&file, &list), vec![path.clone()]);
        prop_assert_eq!(suffix_matches(&path, &list), vec![path]);
    }

    #[test]
    fn an_encoded_path_has_no_control_character(path in "\\PC{0,12}|[\\x00-\\x1f%a]{0,8}") {
        let encoded = encode_path(&path);
        prop_assert!(!encoded.chars().any(char::is_control));
    }

    #[test]
    fn a_path_without_percent_or_control_is_encoded_as_it_is(path in "[a-z/.é]{0,12}") {
        prop_assert_eq!(encode_path(&path), path);
    }
}

#[test]
fn a_suffix_that_is_not_a_number_stays_in_the_path() {
    assert_eq!(split_position("docs/a.md:x"), ("docs/a.md:x", ""));
    assert_eq!(split_position("docs/a.md:x:7"), ("docs/a.md:x", ":7"));
}

#[test]
fn an_absolute_name_or_one_going_up_names_nothing_even_when_a_file_spells_it() {
    assert!(suffix_matches("/a.md", &files(&["/a.md"])).is_empty());
    assert!(suffix_matches("../a.md", &files(&["x/../a.md"])).is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn a_path_written_as_a_target_is_never_a_url(
        path in "(https?|HTTP|mailto|ftps?|C|[a-z])?(:|%|#|/|\\\\|\\.|[a-z0-9]){0,8}",
        pos in prop::option::of((1usize..100, 1usize..100)),
    ) {
        let pos = pos.map(|(line, col)| LinePos { line, col });
        let target = target_of(&path, pos);
        prop_assert!(!is_external_url(&target), "{}", target);
    }
}
