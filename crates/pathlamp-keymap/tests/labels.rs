//! The label table: every command string a shipped profile binds has a
//! short label and a group, and the lint keeps the table honest.

use pathlamp_keymap::{PROFILE_NAMES, base, labels, lint_labels, lint_shipped, load, load_labels};

const TABLE: &str = r#"
groups = ["move", "search"]

[labels]
"view.scroll unit=line" = ["move", "line down"]
"search.next" = ["search", "next match"]
"#;

fn problems(table: &str, base_text: &str, profile_text: &str) -> Vec<String> {
    let labels = load_labels(table).unwrap();
    let base = load("base.toml", base_text).unwrap();
    let profile = load("p.toml", profile_text).unwrap();
    lint_labels(&labels, &base, &[profile])
        .into_iter()
        .map(|p| format!("{}: {}", p.command, p.problem))
        .collect()
}

#[test]
fn a_table_loads_with_its_groups_in_order_and_looks_labels_up() {
    let table = load_labels(TABLE).unwrap();
    assert_eq!(table.groups(), ["move", "search"]);
    let label = table.get("search.next").unwrap();
    assert_eq!(
        (label.group.as_str(), label.label.as_str()),
        ("search", "next match")
    );
    assert!(table.get("search.prev").is_none());
    assert_eq!(table.entries().len(), 2);
}

#[test]
fn a_malformed_table_does_not_load() {
    assert!(load_labels("not toml [").is_err());
    assert!(load_labels("groups = [\"a\"]\n[labels]\n\"x\" = \"a\"\n").is_err());
    assert!(load_labels("groups = [\"a\"]\n[labels]\n\"x\" = [\"a\"]\n").is_err());
}

#[test]
fn a_load_error_names_the_file_and_the_row() {
    let error = load_labels("groups = [\"a\"]\n[labels]\n\"x\" = [\"a\"]\n").unwrap_err();
    assert_eq!(error.to_string(), "labels.toml: `x` must be [group, label]");
}

#[test]
fn the_shipped_table_has_groups_and_entries() {
    let table = labels();
    assert!(table.groups().len() >= 7);
    assert!(table.entries().len() > 50);
    assert_eq!(
        table
            .get("view.scroll unit=half_page count=-1")
            .map(|l| l.label.as_str()),
        Some("half page up")
    );
}

#[test]
fn every_label_is_at_most_20_characters_lower_case_and_short() {
    for (command, label) in labels().entries() {
        let text = &label.label;
        assert!(!text.is_empty(), "`{command}` has an empty label");
        assert!(
            text.chars().count() <= 20,
            "`{command}`: `{text}` is over 20 characters"
        );
        assert_eq!(
            *text,
            text.to_lowercase(),
            "`{command}`: `{text}` is not lower case"
        );
        assert!(
            text.split_whitespace().count() <= 3,
            "`{command}`: `{text}` is over 3 words"
        );
    }
}

#[test]
fn every_group_of_every_label_is_in_the_group_list() {
    let table = labels();
    for (command, label) in table.entries() {
        assert!(
            table.groups().contains(&label.group),
            "`{command}`: group `{}`",
            label.group
        );
    }
}

#[test]
fn every_command_string_a_shipped_profile_binds_has_a_label() {
    let table = labels();
    let mut files = vec![base()];
    files.extend(
        PROFILE_NAMES
            .iter()
            .map(|n| pathlamp_keymap::profile(n).unwrap()),
    );
    for file in files {
        for entry in &file.entries {
            assert!(
                table.get(&entry.command).is_some(),
                "no label for `{}`",
                entry.command
            );
        }
    }
}

#[test]
fn the_shipped_profiles_and_table_lint_clean() {
    let report = lint_shipped(&[]).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let files: Vec<_> = PROFILE_NAMES
        .iter()
        .map(|n| pathlamp_keymap::profile(n).unwrap())
        .collect();
    assert_eq!(lint_labels(labels(), &base(), &files), []);
}

#[test]
fn a_consistent_table_lints_clean() {
    let found = problems(
        TABLE,
        "document = [[\"j\", \"view.scroll unit=line\"]]",
        "document = [[\"n\", \"search.next\"]]",
    );
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_bound_command_without_a_label_is_reported() {
    let found = problems(
        TABLE,
        "document = [[\"j\", \"view.scroll unit=line\"]]",
        "document = [[\"n\", \"search.next\"], [\"p\", \"search.prev\"]]",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("search.prev:") && found[0].contains("no label"),
        "{found:?}"
    );
}

#[test]
fn a_label_for_a_command_nothing_binds_is_reported() {
    let found = problems(
        TABLE,
        "document = [[\"j\", \"view.scroll unit=line\"]]",
        "document = [[\"q\", \"view.scroll unit=line\"]]",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("search.next:") && found[0].contains("bound by no"),
        "{found:?}"
    );
}

#[test]
fn a_label_in_an_unknown_group_is_reported() {
    let table = "groups = [\"move\"]\n[labels]\n\"search.next\" = [\"search\", \"next match\"]\n";
    let found = problems(
        table,
        "document = []",
        "document = [[\"n\", \"search.next\"]]",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("search.next:") && found[0].contains("unknown group"),
        "{found:?}"
    );
}

#[test]
fn a_group_has_a_display_title_its_own_or_its_name_capitalised() {
    let table = load_labels(
        "groups = [\"move\", \"links\"]\n[titles]\nlinks = \"Links & history\"\n[labels]\n",
    )
    .unwrap();
    assert_eq!(table.title("links"), "Links & history");
    assert_eq!(table.title("move"), "Move");
    assert_eq!(table.title("unlisted"), "Unlisted");
    assert_eq!(table.title(""), "");
}

#[test]
fn a_title_of_an_unlisted_group_or_one_that_is_no_string_does_not_load() {
    let error = load_labels("groups = [\"a\"]\n[titles]\nb = \"B\"\n[labels]\n").unwrap_err();
    assert_eq!(
        error.to_string(),
        "labels.toml: the title `b` names no group"
    );
    assert!(load_labels("groups = [\"a\"]\n[titles]\na = 1\n[labels]\n").is_err());
    assert!(load_labels("groups = [\"a\"]\ntitles = 1\n[labels]\n").is_err());
}

#[test]
fn the_shipped_groups_read_as_titles_and_the_entries_keep_the_order_written() {
    let table = labels();
    let titles: Vec<String> = table.groups().iter().map(|g| table.title(g)).collect();
    assert_eq!(
        titles,
        [
            "Move",
            "Search",
            "Links & history",
            "Panes",
            "Select",
            "View",
            "Session",
            "Prompt"
        ]
    );
    let moves: Vec<&str> = table
        .entries()
        .iter()
        .filter(|(_, label)| label.group == "move")
        .map(|(_, label)| label.label.as_str())
        .take(4)
        .collect();
    assert_eq!(moves, ["line down", "line up", "page down", "page up"]);
}
