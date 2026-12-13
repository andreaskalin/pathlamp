//! The `[commands.<name>]` tables: the five fields, the name rule, the
//! issues with their lines, and the layering by name.

use pathlamp_ext::{Declaration, Issue, Mode, Stdin, Stdout, merge, parse};

fn declaration(name: &str, run: &str) -> Declaration {
    Declaration {
        name: name.to_owned(),
        run: run.to_owned(),
        mode: Mode::Async,
        stdin: None,
        stdout: Stdout::Ignore,
        timeout: None,
    }
}

#[test]
fn a_table_with_the_five_fields_is_one_declaration() {
    let parsed = parse(
        "[commands.word_count]\n\
         run     = \"~/.config/pathlamp/bin/word-count.sh\"\n\
         mode    = \"filter\"\n\
         stdin   = \"document\"\n\
         stdout  = \"status\"\n\
         timeout = \"2s\"\n",
    );
    assert_eq!(parsed.issues, []);
    assert_eq!(
        parsed.commands,
        [Declaration {
            name: "word_count".to_owned(),
            run: "~/.config/pathlamp/bin/word-count.sh".to_owned(),
            mode: Mode::Filter,
            stdin: Some(Stdin::Document),
            stdout: Stdout::Status,
            timeout: Some("2s".to_owned()),
        }]
    );
}

#[test]
fn every_value_of_the_three_choices_is_accepted() {
    let text = "[commands.a]\nrun = \"a\"\nmode = \"async\"\nstdin = \"selection\"\nstdout = \"commands\"\n\
                [commands.b]\nrun = \"b\"\nmode = \"foreground\"\nstdin = \"none\"\nstdout = \"ignore\"\n";
    let parsed = parse(text);
    assert_eq!(parsed.issues, []);
    let modes: Vec<_> = parsed
        .commands
        .iter()
        .map(|d| (d.mode, d.stdin, d.stdout))
        .collect();
    assert_eq!(
        modes,
        [
            (Mode::Async, Some(Stdin::Selection), Stdout::Commands),
            (Mode::Foreground, Some(Stdin::None), Stdout::Ignore),
        ]
    );
}

#[test]
fn only_run_is_required_and_the_rest_default() {
    let parsed = parse("[commands.x]\nrun = \"/bin/true\"\n");
    assert_eq!(parsed.issues, []);
    assert_eq!(parsed.commands, [declaration("x", "/bin/true")]);
}

#[test]
fn omitting_mode_is_the_same_declaration_as_async() {
    let omitted = parse("[commands.wc]\nrun = \"/bin/wc -w\"\n");
    let explicit = parse("[commands.wc]\nrun = \"/bin/wc -w\"\nmode = \"async\"\n");
    assert_eq!(omitted, explicit);
    assert_eq!(
        omitted.commands[0].description(),
        explicit.commands[0].description()
    );
}

#[test]
fn the_command_is_in_the_user_namespace_and_its_description_names_the_program() {
    let d = declaration("word_count", "~/bin/word-count.sh --words");
    assert_eq!(d.command(), "user.word_count");
    assert!(
        d.description().contains("`~/bin/word-count.sh`"),
        "{}",
        d.description()
    );
}

#[test]
fn run_is_split_on_whitespace_with_no_shell() {
    let d = declaration("x", "  ~/bin/tool  --flag\tvalue '$HOME' a|b ");
    assert_eq!(
        d.argv(),
        ["~/bin/tool", "--flag", "value", "'$HOME'", "a|b"]
    );
}

#[test]
fn a_bad_name_is_an_issue_on_its_line_naming_the_key_and_the_rest_still_load() {
    let text = "[commands.good]\nrun = \"a\"\n\
                [commands.Word]\nrun = \"b\"\n\
                [commands.\"a.b\"]\nrun = \"c\"\n\
                [commands.1x]\nrun = \"d\"\n\
                [commands.also_good]\nrun = \"e\"\n";
    let parsed = parse(text);
    let names: Vec<_> = parsed.commands.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["good", "also_good"]);
    let lines: Vec<_> = parsed.issues.iter().map(|i| i.line).collect();
    assert_eq!(lines, [3, 5, 7]);
    for (issue, key) in parsed.issues.iter().zip(["Word", "a.b", "1x"]) {
        assert!(
            issue.message.contains(&format!("`commands.{key}`")),
            "{issue:?}"
        );
    }
}

#[test]
fn an_inline_table_under_commands_is_a_declaration_too() {
    let parsed = parse("[commands]\nx = { run = \"a\" }\nBad = { run = \"b\" }\n");
    assert_eq!(parsed.commands, [declaration("x", "a")]);
    assert_eq!(parsed.issues.len(), 1);
    assert_eq!(parsed.issues[0].line, 3);
}

#[test]
fn a_declaration_without_run_or_with_an_empty_run_is_skipped() {
    let parsed = parse("[commands.a]\nmode = \"async\"\n[commands.b]\nrun = \"   \"\n");
    assert_eq!(parsed.commands, []);
    assert_eq!(parsed.issues.len(), 2, "{:?}", parsed.issues);
    assert_eq!(parsed.issues[0].line, 1);
    assert!(parsed.issues[0].message.contains("`run`"));
    assert_eq!(parsed.issues[1].line, 4);
}

#[test]
fn a_value_that_is_not_one_of_the_choices_skips_the_declaration() {
    let text = "[commands.a]\nrun = \"a\"\nmode = \"sync\"\n\
                [commands.b]\nrun = \"b\"\nstdin = 3\n\
                [commands.c]\nrun = \"c\"\nstdout = \"screen\"\n\
                [commands.d]\nrun = \"d\"\ntimeout = 5\n\
                [commands.e]\nrun = 7\n";
    let parsed = parse(text);
    assert_eq!(parsed.commands, []);
    let lines: Vec<_> = parsed.issues.iter().map(|i| i.line).collect();
    assert_eq!(lines, [3, 6, 9, 12, 14], "{:?}", parsed.issues);
}

#[test]
fn an_unknown_field_is_an_issue_and_the_declaration_still_loads() {
    let parsed = parse("[commands.a]\nrun = \"a\"\nshell = true\n");
    assert_eq!(parsed.commands, [declaration("a", "a")]);
    assert_eq!(
        parsed.issues,
        [Issue {
            line: 3,
            message: "no field `shell` in `commands.a` (the fields are run, mode, stdin, stdout, timeout)"
                .to_owned()
        }]
    );
}

#[test]
fn a_misspelt_field_says_which_was_meant() {
    let parsed = parse("[commands.a]\nrun = \"a\"\nstdot = \"pane\"\n");
    assert_eq!(parsed.issues.len(), 1, "{:?}", parsed.issues);
    assert_eq!(parsed.issues[0].line, 3);
    assert_eq!(
        parsed.issues[0].message,
        "no field `stdot` in `commands.a`; did you mean `stdout`? \
         (the fields are run, mode, stdin, stdout, timeout)"
    );
}

#[test]
fn commands_that_is_not_a_table_and_an_entry_that_is_not_one_are_issues() {
    let parsed = parse("commands = 3\n");
    assert_eq!(parsed.commands, []);
    assert_eq!(parsed.issues.len(), 1);
    assert_eq!(parsed.issues[0].line, 1);
    let parsed = parse("[commands]\nx = \"/bin/true\"\n");
    assert_eq!(parsed.commands, []);
    assert_eq!(parsed.issues.len(), 1);
    assert_eq!(parsed.issues[0].line, 2);
}

#[test]
fn a_file_without_commands_or_that_is_not_toml_declares_nothing_and_reports_nothing() {
    assert_eq!(parse("[view]\nwrap = false\n"), Default::default());
    // Text that is not TOML is the options loader's to report.
    assert_eq!(parse("[commands.x\nrun = "), Default::default());
}

#[test]
fn a_later_layer_replaces_a_declaration_by_name_and_the_set_is_sorted() {
    let base = vec![declaration("x", "base-x"), declaration("only_base", "b")];
    let user = vec![declaration("x", "user-x"), declaration("a_user", "u")];
    let merged = merge([base, user]);
    assert_eq!(
        merged,
        [
            declaration("a_user", "u"),
            declaration("only_base", "b"),
            declaration("x", "user-x"),
        ]
    );
}

#[test]
fn a_filter_without_a_timeout_is_an_issue_on_its_table_and_is_not_declared() {
    let parsed = parse(
        "[commands.ok]\nrun = \"a\"\nmode = \"filter\"\ntimeout = \"1s\"\n\
         [commands.bad]\nrun = \"b\"\nmode = \"filter\"\n\
         [commands.late]\nmode = \"filter\"\nrun = \"c\"\n",
    );
    let names: Vec<_> = parsed.commands.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["ok"]);
    let lines: Vec<_> = parsed.issues.iter().map(|i| i.line).collect();
    assert_eq!(lines, [5, 8], "{:?}", parsed.issues);
    for issue in &parsed.issues {
        assert!(issue.message.contains("timeout"), "{}", issue.message);
    }
}

#[test]
fn a_timeout_that_is_not_an_integer_and_a_unit_is_an_issue_on_its_line() {
    for (mode, bad) in [("filter", "2 s"), ("async", "soon"), ("async", "0s")] {
        let parsed = parse(&format!(
            "[commands.x]\nrun = \"a\"\nmode = \"{mode}\"\ntimeout = \"{bad}\"\n"
        ));
        assert_eq!(parsed.commands, [], "{bad}");
        assert_eq!(parsed.issues.len(), 1, "{bad}: {:?}", parsed.issues);
        assert_eq!(parsed.issues[0].line, 4, "{bad}");
        assert!(parsed.issues[0].message.contains("commands.x.timeout"));
    }
}

#[test]
fn a_timeout_on_an_async_command_is_accepted_and_none_is_too() {
    let parsed = parse(
        "[commands.a]\nrun = \"a\"\nmode = \"async\"\ntimeout = \"2s\"\n\
         [commands.b]\nrun = \"b\"\n\
         [commands.c]\nrun = \"c\"\nmode = \"foreground\"\n",
    );
    assert_eq!(parsed.issues, []);
    assert_eq!(parsed.commands.len(), 3);
}

#[test]
fn a_description_names_the_mode_as_the_configuration_writes_it() {
    for mode in ["async", "filter", "foreground"] {
        let timeout = if mode == "filter" {
            "timeout = \"1s\"\n"
        } else {
            ""
        };
        let parsed = parse(&format!(
            "[commands.a]\nrun = \"a\"\nmode = \"{mode}\"\n{timeout}"
        ));
        assert_eq!(parsed.issues, [], "{mode}");
        assert!(
            parsed.commands[0]
                .description()
                .contains(&format!("in mode `{mode}`")),
            "{mode}: {}",
            parsed.commands[0].description()
        );
    }
}

#[test]
fn a_value_outside_the_choices_gets_a_message_listing_them_quoted() {
    let parsed = parse(
        "[commands.a]\nrun = \"a\"\nmode = \"sync\"\n\
         [commands.b]\nrun = \"b\"\nstdin = \"x\"\n\
         [commands.c]\nrun = \"c\"\nstdout = \"screen\"\n",
    );
    let messages: Vec<&str> = parsed.issues.iter().map(|i| i.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "`commands.a.mode` must be one of \"async\", \"filter\", \"foreground\"",
            "`commands.b.stdin` must be one of \"selection\", \"document\", \"none\"",
            "`commands.c.stdout` must be one of \"commands\", \"status\", \"ignore\"",
        ]
    );
}
