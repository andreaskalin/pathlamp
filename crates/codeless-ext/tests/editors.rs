//! The editor table and the choice of editor: the arguments each form
//! gives, the fallback, the basename rule, a user table over the
//! shipped one, and the documentation's copy of the table.

use codeless_ext::editors::EditorTable;
use codeless_ext::{Issue, choose};
use proptest::prelude::*;

const FILE: &str = "/home/reader/notes/README.md";

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

fn argv(table: &EditorTable, editor: &str) -> Vec<String> {
    table.argv(&words(editor), FILE, 42, 7)
}

// The forms.

#[test]
fn vim_gets_a_cursor_call_with_line_and_column_then_the_file() {
    let table = EditorTable::shipped();
    for editor in ["vi", "vim", "nvim"] {
        assert_eq!(
            argv(&table, editor),
            [editor, "+call cursor(42,7)", FILE],
            "{editor}"
        );
    }
}

#[test]
fn helix_gets_the_file_with_line_and_column_in_one_argument() {
    assert_eq!(
        argv(&EditorTable::shipped(), "hx"),
        ["hx", &format!("{FILE}:42:7")]
    );
}

#[test]
fn a_row_without_a_column_gives_the_line_alone() {
    assert_eq!(argv(&EditorTable::shipped(), "pico"), ["pico", "+42", FILE]);
}

#[test]
fn notepad_gets_the_file_alone() {
    assert_eq!(argv(&EditorTable::shipped(), "notepad"), ["notepad", FILE]);
}

#[test]
fn an_editor_not_in_the_table_gets_the_fallback_line_then_the_file() {
    assert_eq!(argv(&EditorTable::shipped(), "ed"), ["ed", "+42", FILE]);
}

#[test]
fn the_editor_s_own_words_come_first_and_stay_as_they_are() {
    assert_eq!(
        argv(&EditorTable::shipped(), "code --wait"),
        ["code", "--wait", "--goto", &format!("{FILE}:42:7")]
    );
}

#[test]
fn the_basename_without_exe_cmd_or_bat_finds_the_row() {
    let table = EditorTable::shipped();
    assert_eq!(
        argv(&table, "notepad++.exe"),
        ["notepad++.exe", "-n42", "-c7", FILE]
    );
    assert_eq!(
        argv(&table, "code.cmd"),
        ["code.cmd", "--goto", &format!("{FILE}:42:7")]
    );
    assert_eq!(
        argv(&table, "/usr/local/bin/nvim"),
        ["/usr/local/bin/nvim", "+call cursor(42,7)", FILE]
    );
    assert_eq!(
        argv(&table, r"C:\Tools\hx.bat"),
        [r"C:\Tools\hx.bat", &format!("{FILE}:42:7")]
    );
}

#[test]
fn every_shipped_row_names_the_file() {
    let table = EditorTable::shipped();
    for row in table.editors() {
        for name in &row.names {
            let got = table.argv(std::slice::from_ref(name), FILE, 3, 4);
            assert!(got.iter().any(|arg| arg.contains(FILE)), "{name}: {got:?}");
        }
    }
}

fn path() -> impl Strategy<Value = String> {
    // Spaces, placeholders, colons, quotes and non-ASCII letters, which
    // a shell or a naive replacement would split or rewrite.
    // The placeholders are drawn whole, so that they turn up in a path.
    let piece = prop_oneof![
        Just("{line}".to_owned()),
        Just("{col}".to_owned()),
        Just("{file}".to_owned()),
        proptest::string::string_regex(r#"[a-zA-Z0-9 :{}"'$;é/._+-]{1,10}"#).unwrap(),
    ];
    proptest::collection::vec(piece, 1..6)
        .prop_map(|pieces| format!("/nonexistent/{}", pieces.concat()))
}

proptest! {
    #[test]
    fn the_path_arrives_as_one_argument_unchanged_in_every_row(
        file in path(),
        line in 1usize..100_000,
        col in 1usize..1_000,
    ) {
        let table = EditorTable::shipped();
        let mut editors: Vec<String> = table
            .editors()
            .iter()
            .flat_map(|row| row.names.clone())
            .collect();
        editors.push("not-in-the-table".to_owned());
        for editor in editors {
            let got = table.argv(std::slice::from_ref(&editor), &file, line, col);
            let at = format!("{file}:{line}:{col}");
            prop_assert!(
                got.iter().any(|arg| *arg == file || *arg == at),
                "{}: {:?}", editor, got
            );
            prop_assert_eq!(got.len(), table.argv(std::slice::from_ref(&editor), "f", 1, 1).len());
        }
    }
}

// A user table over the shipped one.

#[test]
fn a_user_entry_naming_vim_changes_what_vim_gets_and_leaves_the_others() {
    let mut table = EditorTable::shipped();
    table
        .replace("[[editor]]\nnames = [\"vim\"]\nargs = [\"{file}\", \"+{line}\"]\n")
        .unwrap();
    assert_eq!(argv(&table, "vim"), ["vim", FILE, "+42"]);
    assert_eq!(argv(&table, "nvim"), ["nvim", "+call cursor(42,7)", FILE]);
}

#[test]
fn a_user_entry_naming_a_new_editor_positions_it_instead_of_the_fallback() {
    let mut table = EditorTable::shipped();
    table
        .replace(
            "[[editor]]\nnames = [\"ne\"]\nargs = [\"+{line},{col}\", \"{file}\"]\nwait = \"-w\"\n",
        )
        .unwrap();
    assert_eq!(argv(&table, "ne"), ["ne", "+42,7", FILE]);
}

#[test]
fn a_user_fallback_replaces_the_shipped_one() {
    let mut table = EditorTable::shipped();
    table.replace("[fallback]\nargs = [\"{file}\"]\n").unwrap();
    assert_eq!(argv(&table, "ed"), ["ed", FILE]);
    assert_eq!(argv(&table, "hx"), ["hx", &format!("{FILE}:42:7")]);
}

#[test]
fn text_that_does_not_parse_is_an_issue_with_its_line_and_changes_nothing() {
    let mut table = EditorTable::shipped();
    let issue: Issue = table
        .replace("[fallback]\nargs = [\"{file}\"]\n\n[[editor]\nnames = [\"vim\"]\n")
        .unwrap_err();
    assert_eq!(issue.line, 4, "{issue:?}");
    assert_eq!(table, EditorTable::shipped());
}

#[test]
fn an_entry_without_args_is_an_issue_with_its_line_and_changes_nothing() {
    let mut table = EditorTable::shipped();
    let issue = table
        .replace(
            "[fallback]\nargs = [\"{file}\"]\n\n[[editor]]\nnames = [\"vim\"]\nwait = \"-f\"\n",
        )
        .unwrap_err();
    assert_eq!(issue.line, 4, "{issue:?}");
    assert!(issue.message.contains("args"), "{issue:?}");
    assert_eq!(table, EditorTable::shipped());
}

#[test]
fn a_field_of_the_wrong_kind_is_an_issue_with_its_line() {
    let mut table = EditorTable::shipped();
    let issue = table
        .replace("[[editor]]\nnames = [\"vim\"]\nargs = \"{file}\"\n")
        .unwrap_err();
    assert_eq!(issue.line, 3, "{issue:?}");
    assert_eq!(table, EditorTable::shipped());
}

#[test]
fn the_table_gives_its_rows_in_order() {
    let table = EditorTable::shipped();
    let rows = table.editors();
    assert!(!rows.is_empty());
    assert!(rows.iter().any(|row| row.names.iter().any(|n| n == "vim")));
    assert!(rows.iter().all(|row| !row.names.is_empty()));
    let mut changed = EditorTable::shipped();
    changed
        .replace("[[editor]]\nnames = [\"ne\"]\nargs = [\"{file}\"]\n")
        .unwrap();
    let names = changed.editors().last().unwrap().names.clone();
    assert_eq!(names, ["ne"]);
    assert_eq!(changed.editors().len(), rows.len() + 1);
}

fn refused(text: &str) -> Issue {
    let mut table = EditorTable::shipped();
    let issue = table.replace(text).unwrap_err();
    assert_eq!(table, EditorTable::shipped());
    issue
}

#[test]
fn a_fallback_with_names_wait_or_verified_is_refused_as_an_unknown_field() {
    for field in ["names = [\"vim\"]", "wait = \"-w\"", "verified = true"] {
        let issue = refused(&format!("[fallback]\nargs = [\"{{file}}\"]\n{field}\n"));
        assert_eq!(issue.line, 3, "{field}: {issue:?}");
        assert!(issue.message.contains("no field"), "{field}: {issue:?}");
    }
}

#[test]
fn a_wait_or_verified_of_the_wrong_kind_is_named_as_such() {
    let issue = refused("[[editor]]\nnames = [\"ne\"]\nargs = [\"{file}\"]\nwait = 1\n");
    assert_eq!(issue.line, 4, "{issue:?}");
    assert!(issue.message.contains("must be a string"), "{issue:?}");
    let issue = refused("[[editor]]\nnames = [\"ne\"]\nargs = [\"{file}\"]\nverified = \"yes\"\n");
    assert_eq!(issue.line, 4, "{issue:?}");
    assert!(issue.message.contains("true or false"), "{issue:?}");
}

#[test]
fn a_named_row_takes_names_wait_and_verified() {
    let mut table = EditorTable::shipped();
    table
        .replace(
            "[[editor]]\nnames = [\"ne\"]\nargs = [\"{file}\"]\nwait = \"-w\"\nverified = false\n",
        )
        .unwrap();
    let row = table.editors().last().unwrap();
    assert_eq!(row.names, ["ne"]);
    assert_eq!(row.wait.as_deref(), Some("-w"));
    assert!(!row.verified);
}

// The choice.

#[test]
fn visual_wins_over_editor_and_editor_over_the_option() {
    assert_eq!(
        choose(Some("nvim"), Some("vim"), "nano"),
        Some(words("nvim"))
    );
    assert_eq!(choose(None, Some("vim"), "nano"), Some(words("vim")));
    assert_eq!(choose(None, None, "nano -R"), Some(words("nano -R")));
    assert_eq!(choose(None, None, ""), None);
}

#[test]
fn an_empty_or_whitespace_value_counts_as_unset() {
    assert_eq!(choose(Some(""), Some("  \t"), "nano"), Some(words("nano")));
    assert_eq!(choose(Some(" "), None, " "), None);
}

#[test]
fn a_value_is_split_on_whitespace_into_words() {
    assert_eq!(
        choose(None, Some("code --wait"), ""),
        Some(vec!["code".to_owned(), "--wait".to_owned()])
    );
}

// The documentation.

const BEGIN: &str = "<!-- editors: generated from crates/codeless-ext/editors.toml -->";
const END: &str = "<!-- /editors -->";

#[test]
fn the_table_in_the_configuration_guide_is_the_one_rendered_from_the_shipped_file() {
    let guide = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/configuration.md"),
    )
    .unwrap();
    let expected = EditorTable::shipped().markdown();
    let found = guide
        .split_once(BEGIN)
        .and_then(|(_, rest)| rest.split_once(END))
        .map(|(between, _)| between.trim());
    assert!(
        found == Some(expected.trim()),
        "docs/configuration.md, between the markers, must be:\n\n{BEGIN}\n{}\n{END}\n",
        expected.trim()
    );
}
