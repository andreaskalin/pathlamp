//! Which rule wins does not depend on how the rules of a file are held:
//! pathlamp looks up the plain ones and matches those with wildcards, and
//! what a walk finds is what one set of them all gives. The `ignore` crate
//! is the oracle, with files of some hundred rules that it still makes one
//! set of, each of a form that it reads as git does. Story
//! tags-and-ignores-in-bounds.
#![cfg(unix)]

use std::fs;

use ignore::gitignore::GitignoreBuilder;
use pathlamp_fs::{WalkOptions, walk};
use proptest::prelude::*;

/// A rule for some of the names of [`names`], half of them exceptions.
fn rule() -> impl Strategy<Value = String> {
    let letter = || prop::sample::select(vec!["a", "b", "c", "d"]);
    let body = prop_oneof![
        (letter(), letter(), letter()).prop_map(|(a, b, c)| format!("{a}{b}{c}")),
        (letter(), letter()).prop_map(|(a, b)| format!("{a}*{b}")),
        (letter(), letter()).prop_map(|(a, b)| format!("?{a}{b}")),
        (letter(), letter(), letter()).prop_map(|(a, b, c)| format!("[{a}{b}]?{c}")),
        (letter(), letter(), letter()).prop_map(|(a, b, c)| format!("{a}[!{b}{c}]*")),
        (letter(), letter()).prop_map(|(a, b)| format!("/{a}{b}*")),
    ];
    (any::<bool>(), body).prop_map(|(keep, body)| if keep { format!("!{body}") } else { body })
}

/// Every word of three of the letters.
fn names() -> Vec<String> {
    let letters = ["a", "b", "c", "d"];
    let mut names = Vec::new();
    for a in letters {
        for b in letters {
            for c in letters {
                names.push(format!("{a}{b}{c}"));
            }
        }
    }
    names
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Rules that match nothing lie between those that do, so that these
    /// are far from each other in the file.
    #[test]
    fn guard_what_a_walk_finds_is_what_one_set_of_the_rules_gives(
        rules in prop::collection::vec((rule(), 0usize..120), 1..12),
    ) {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-rules-in-sets-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        let mut text = String::new();
        for (at, (rule, between)) in rules.iter().enumerate() {
            text.push_str(rule);
            text.push('\n');
            for n in 0..*between {
                text.push_str(&format!("*none{at}_{n}*\n"));
            }
        }
        for name in names() {
            fs::write(root.join(name), "").unwrap();
        }
        fs::write(root.join(".gitignore"), &text).unwrap();
        let mut builder = GitignoreBuilder::new(&root);
        for line in text.lines() {
            builder.add_line(None, line).unwrap();
        }
        let one_set = builder.build().unwrap();
        let expected: Vec<_> = names()
            .into_iter()
            .map(|name| root.join(name))
            .filter(|path| !one_set.matched(path, false).is_ignore())
            .collect();
        prop_assert_eq!(walk(&root, WalkOptions::default()), expected);
    }
}
