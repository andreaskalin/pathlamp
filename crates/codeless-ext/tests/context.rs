//! The context variables from the facts: set when the fact exists, unset
//! when it does not, never empty.

use codeless_ext::context::{Facts, Socket, VARIABLES, environment};
use proptest::prelude::*;

fn value<'a>(set: &'a [(&'static str, Option<String>)], name: &str) -> Option<&'a str> {
    set.iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("{name} is not listed"))
        .1
        .as_deref()
}

#[test]
fn all_seven_variables_are_set_from_a_full_set_of_facts() {
    let set = environment(&Facts {
        socket: Some(Socket {
            path: "/run/user/1000/codeless/work.sock",
            name: "work",
        }),
        file: Some("/p/src/main.rs"),
        position: Some((12, 5)),
        language: Some("rust"),
        root: Some("/p"),
    });
    assert_eq!(
        set,
        [
            (
                "CODELESS_SOCKET",
                Some("/run/user/1000/codeless/work.sock".to_owned())
            ),
            ("CODELESS_SESSION", Some("work".to_owned())),
            ("CODELESS_FILE", Some("/p/src/main.rs".to_owned())),
            ("CODELESS_LINE", Some("12".to_owned())),
            ("CODELESS_COL", Some("5".to_owned())),
            ("CODELESS_LANG", Some("rust".to_owned())),
            ("CODELESS_ROOT", Some("/p".to_owned())),
        ]
    );
}

#[test]
fn a_fact_that_does_not_exist_leaves_its_variable_unset() {
    let set = environment(&Facts {
        root: Some("/p"),
        ..Facts::default()
    });
    for name in VARIABLES {
        let expected = (name == "CODELESS_ROOT").then_some("/p");
        assert_eq!(value(&set, name), expected, "{name}");
    }
}

#[test]
fn the_variables_are_listed_in_the_order_of_the_contract() {
    let names: Vec<_> = environment(&Facts::default())
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, VARIABLES);
}

#[test]
fn an_empty_fact_is_unset_not_empty() {
    let set = environment(&Facts {
        socket: Some(Socket { path: "", name: "" }),
        file: Some(""),
        position: None,
        language: Some(""),
        root: Some(""),
    });
    assert!(set.iter().all(|(_, v)| v.is_none()), "{set:?}");
}

fn facts() -> impl Strategy<
    Value = (
        Option<(String, String)>,
        Option<String>,
        Option<(usize, usize)>,
        Option<String>,
        Option<String>,
    ),
> {
    (
        proptest::option::of((".{0,12}", ".{0,12}")),
        proptest::option::of(".{0,12}"),
        proptest::option::of((1usize..1_000_000, 1usize..1_000_000)),
        proptest::option::of("[a-z]{0,8}"),
        proptest::option::of(".{0,12}"),
    )
}

proptest! {
    #[test]
    fn a_variable_is_set_exactly_when_its_fact_exists_and_never_empty(
        (socket, file, position, language, root) in facts()
    ) {
        let set = environment(&Facts {
            socket: socket.as_ref().map(|(p, n)| Socket { path: p, name: n }),
            file: file.as_deref(),
            position,
            language: language.as_deref(),
            root: root.as_deref(),
        });
        prop_assert_eq!(set.len(), 7);
        for (name, v) in &set {
            if let Some(v) = v {
                prop_assert!(!v.is_empty(), "{} is set empty", name);
            }
        }
        let non_empty = |s: &Option<String>| s.clone().filter(|s| !s.is_empty());
        prop_assert_eq!(
            value(&set, "CODELESS_SOCKET").map(str::to_owned),
            socket.as_ref().map(|(p, _)| p.clone()).filter(|p| !p.is_empty())
        );
        prop_assert_eq!(
            value(&set, "CODELESS_SESSION").map(str::to_owned),
            socket.as_ref().map(|(_, n)| n.clone()).filter(|n| !n.is_empty())
        );
        prop_assert_eq!(value(&set, "CODELESS_FILE").map(str::to_owned), non_empty(&file));
        prop_assert_eq!(value(&set, "CODELESS_LANG").map(str::to_owned), non_empty(&language));
        prop_assert_eq!(value(&set, "CODELESS_ROOT").map(str::to_owned), non_empty(&root));
        prop_assert_eq!(
            value(&set, "CODELESS_LINE").map(str::to_owned),
            position.map(|(l, _)| l.to_string())
        );
        prop_assert_eq!(
            value(&set, "CODELESS_COL").map(str::to_owned),
            position.map(|(_, c)| c.to_string())
        );
    }
}
