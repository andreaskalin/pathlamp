//! `sym.search` with `match=prefix` where many names are on one line:
//! which candidates there are, in what order, and where each is (story
//! prefix-tags-on-one-line). A name's place is the first one at or after
//! the hint's column where it stands alone, else the first of all.

mod sym_support;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use pathlamp_index::{Answer, Hint, Provider, Query, Tier};
use pathlamp_model::{SymbolKind, SymbolRole};
use proptest::prelude::*;
use proptest::sample::{select, subsequence};
use serde_json::json;

use sym_support::{Scratch, call, write};

/// A name, its file, its line, the column it is looked for from, and the
/// letter of its kind.
type Told<'a> = (&'a str, &'a str, usize, Option<usize>, char);

/// Tells of what it is made with.
struct Double(Vec<Hint>);

impl Provider for Double {
    fn name(&self) -> &'static str {
        "double"
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, _query: &Query) -> Answer {
        Answer::Found(self.0.clone())
    }
}

/// What `sym.search` gives for the names that start with `prefix`, at most
/// `limit`, in a project with `files` where `told` is in the file `tags`,
/// or with columns said by a provider. Each is `path:line:column kind name`.
fn search(files: &[(&str, &str)], told: &[Told<'_>], prefix: &str, limit: usize) -> Vec<String> {
    let scratch = Scratch::new("prefix-line");
    let root = scratch.root();
    for (file, text) in files {
        write(&root, file, text);
    }
    let mut session = scratch.session();
    if told.iter().all(|(_, _, _, col, _)| col.is_none()) {
        let tags: String = told
            .iter()
            .map(|(name, file, line, _, kind)| format!("{name}\t{file}\t{line};\"\t{kind}\n"))
            .collect();
        write(&root, "tags", &tags);
    } else {
        let hint = |&(name, path, line, col, kind): &Told<'_>| Hint {
            path: path.to_owned(),
            line,
            col,
            name: name.to_owned(),
            kind: match kind {
                'f' => SymbolKind::Function,
                'm' => SymbolKind::Method,
                other => panic!("{other}"),
            },
            role: SymbolRole::Definition,
            indexed_at: None,
        };
        session.add_symbol_provider(Arc::new(Double(told.iter().map(hint).collect())));
    }
    let params = json!({"name": prefix, "match": "prefix", "limit": limit});
    let result = call(&mut session, "sym.search", params);
    let symbols = result["symbols"].as_array().unwrap();
    let show = |symbol: &serde_json::Value| {
        let (at, text) = (&symbol["location"], |key: &str| symbol[key].as_str());
        let path = Path::new(at["path"].as_str().unwrap());
        let below = path.strip_prefix(&root).unwrap().to_str().unwrap();
        let (line, col) = (&at["pos"]["line"], &at["pos"]["col"]);
        let (kind, name) = (text("kind").unwrap(), text("name").unwrap());
        format!("{}:{line}:{col} {kind} {name}", below.replace('\\', "/"))
    };
    symbols.iter().map(show).collect()
}

/// A tag for each of `names` at the first line of `one.c`.
fn tags<'a>(names: &[&'a str]) -> Vec<Told<'a>> {
    names
        .iter()
        .map(|name| (*name, "one.c", 1, None, 'f'))
        .collect()
}

#[test]
fn guard_names_that_contain_each_other_have_places_of_their_own() {
    let line = "xhelper helper_2 helper help \u{e9}help helpers helper help\n";
    let names = ["help", "helper", "helpers", "helper_2", "helper_", "helpe"];
    assert_eq!(
        search(&[("one.c", line)], &tags(&names), "help", 100),
        [
            "one.c:1:25 function help",
            "one.c:1:18 function helper",
            "one.c:1:9 function helper_2",
            "one.c:1:36 function helpers",
        ]
    );
    assert_eq!(
        search(&[("one.c", line)], &tags(&["xhelper", "xhelp"]), "x", 100),
        ["one.c:1:1 function xhelper"]
    );
}

/// A name that starts or ends with no letter stands alone beside one, and
/// two names may be at places that overlap.
#[test]
fn guard_names_that_are_no_identifiers_are_found_where_they_overlap() {
    let line = "a-b-a-b+ a-b a-\u{e9}\n";
    let names = ["a", "a-", "a-b", "a-b-a", "a-b+", "a-\u{e9}", "a-b-", "a-c"];
    assert_eq!(
        search(&[("one.c", line)], &tags(&names), "a", 100),
        [
            "one.c:1:1 function a",
            "one.c:1:1 function a-",
            "one.c:1:1 function a-b",
            "one.c:1:5 function a-b+",
            "one.c:1:1 function a-b-",
            "one.c:1:1 function a-b-a",
            "one.c:1:14 function a-\u{e9}",
        ]
    );
}

#[test]
fn guard_columns_choose_the_place_of_each_name() {
    // The columns: helper 3, 10 and 22, help 17 and 29.
    let files = [("one.c", "\u{e9} helper helper help helper help\n")];
    let told = [
        ("helper", "one.c", 1, Some(9), 'f'),
        ("help", "one.c", 1, Some(18), 'm'),
        ("helper", "one.c", 1, None, 'f'),
        // No other place is at or after this one: the first is.
        ("help", "one.c", 1, Some(100), 'f'),
        ("helper", "one.c", 1, Some(11), 'f'),
        ("helped", "one.c", 1, Some(1), 'f'),
    ];
    assert_eq!(
        search(&files, &told, "help", 100),
        [
            "one.c:1:17 function help",
            "one.c:1:29 method help",
            "one.c:1:3 function helper",
            "one.c:1:10 function helper",
            "one.c:1:22 function helper",
        ]
    );
}

/// By the name first, then the path, then the place, whatever the order
/// of the tags; the first tag of a place gives the kind.
#[test]
fn guard_several_lines_and_files_are_told_apart_and_in_order() {
    let files = [
        ("one.c", "help helper\nhelper help helper\n\nhelpers\n"),
        ("sub/two.c", "\u{e9} helper help\nhelped\n"),
    ];
    let told = [
        ("helper", "sub/two.c", 1, None, 'f'),
        ("helper", "one.c", 2, None, 'm'),
        ("helper", "./one.c", 2, None, 'f'),
        ("helper", "one.c", 1, None, 'f'),
        ("help", "one.c", 2, None, 'f'),
        ("help", "sub/two.c", 1, None, 'f'),
        ("help", "one.c", 1, None, 'f'),
        ("helped", "sub/two.c", 2, None, 'f'),
        // None of these lines has the name.
        ("helped", "one.c", 2, None, 'f'),
        ("helper", "one.c", 3, None, 'f'),
        ("helper", "one.c", 4, None, 'f'),
        ("helper", "one.c", 9, None, 'f'),
        ("helper", "gone.c", 1, None, 'f'),
    ];
    let all = [
        "one.c:1:1 function help",
        "one.c:2:8 function help",
        "sub/two.c:1:10 function help",
        "sub/two.c:2:1 function helped",
        "one.c:1:6 function helper",
        "one.c:2:1 method helper",
        "sub/two.c:1:3 function helper",
    ];
    assert_eq!(search(&files, &told, "help", 100), all);
}

/// The limit is on the tags that are looked at, in the order of the file
/// `tags`, whether they give a candidate or not.
#[test]
fn guard_the_limit_is_on_the_tags_that_are_looked_at() {
    let files = [("one.c", "help helper helped\n")];
    let told = tags(&["helping", "helper", "help", "helped"]);
    assert_eq!(
        search(&files, &told, "help", 2),
        ["one.c:1:6 function helper"]
    );
    assert_eq!(
        search(&files, &told, "help", 3),
        ["one.c:1:1 function help", "one.c:1:6 function helper"]
    );
}

/// The column, from 1, where `name` is on `line`, by looking at each place.
fn place(line: &str, name: &str, from: usize) -> Option<usize> {
    let line: Vec<char> = line.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let part = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
    let alone = |at: &usize| {
        let before = at.checked_sub(1).and_then(|at| line.get(at));
        let after = line.get(at + name.len());
        line[*at..].starts_with(&name)
            && !(part(name.first()) && part(before))
            && !(part(name.last()) && part(after))
    };
    let places: Vec<usize> = (0..line.len()).filter(alone).map(|at| at + 1).collect();
    let after = places.iter().find(|col| **col >= from);
    after.or(places.first()).copied()
}

const LETTERS: [&str; 7] = ["a", "b", "_", "-", " ", "\u{e9}", "\u{65e5}"];

fn text(length: std::ops::Range<usize>) -> impl Strategy<Value = String> {
    prop::collection::vec(select(&LETTERS[..]), length).prop_map(|letters| letters.concat())
}

/// Every name that starts with `start` and has up to two letters more.
fn names(start: &str) -> Vec<String> {
    let letters = LETTERS.iter().filter(|letter| **letter != " ");
    let more: Vec<&str> = std::iter::once("").chain(letters.copied()).collect();
    let all = more.iter().flat_map(|one| {
        more.iter()
            .map(move |two| format!("{start}{one}{two}"))
            .collect::<Vec<_>>()
    });
    all.collect::<BTreeSet<_>>().into_iter().collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Many short names on a short line of few letters, so that they are
    /// in each other and overlap, are where looking at each place finds
    /// them.
    #[test]
    fn guard_random_names_are_where_a_plain_search_finds_them(
        line in text(1..40),
        (start, picked) in select(vec!["a", "-", "\u{e9}"])
            .prop_flat_map(|start| (Just(start), subsequence(names(start), 1..40))),
        columns in prop::collection::vec(prop::option::of(1..45_usize), 80),
        with_columns: bool,
    ) {
        let told: Vec<Told<'_>> = columns
            .iter()
            .zip(picked.iter().cycle())
            .map(|(col, name)| {
                let col = col.filter(|_| with_columns);
                (name.as_str(), "one.c", 1, col, 'f')
            })
            .collect();
        let expected: BTreeSet<(&str, usize)> = told
            .iter()
            .filter_map(|(name, _, _, col, _)| Some((*name, place(&line, name, col.unwrap_or(1))?)))
            .collect();
        let expected: Vec<String> = expected
            .iter()
            .map(|(name, col)| format!("one.c:1:{col} function {name}"))
            .collect();
        let line = format!("{line}\n");
        prop_assert_eq!(search(&[("one.c", &line)], &told, start, 200), expected);
    }
}
