//! The `[commands.<name>]` tables of a configuration file.

use codeless_command::Registry;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::duration::parse_duration;

/// The top-level table that holds the declarations.
pub const COMMANDS_TABLE: &str = "commands";

/// The namespace every declared command is registered in.
pub const NAMESPACE: &str = "user";

/// How a user command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Detached from the caller; the default.
    Async,
    /// The caller waits for the result, up to the timeout.
    Filter,
    /// The program is given the terminal.
    Foreground,
}

/// What a user command's program reads on its standard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stdin {
    Selection,
    Document,
    None,
}

/// What is done with a user command's standard output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stdout {
    Commands,
    Status,
    Ignore,
}

/// One declared command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// The key of its table: `word_count` for `[commands.word_count]`.
    pub name: String,
    /// The program and its fixed arguments, as written.
    pub run: String,
    pub mode: Mode,
    /// `None` when the declaration does not say.
    pub stdin: Option<Stdin>,
    pub stdout: Stdout,
    /// The timeout as written, when given.
    pub timeout: Option<String>,
}

impl Declaration {
    /// The command's name in the registry: `user.<name>`.
    pub fn command(&self) -> String {
        format!("{NAMESPACE}.{}", self.name)
    }

    /// The program and its arguments: `run` split on whitespace.
    pub fn argv(&self) -> Vec<String> {
        self.run.split_whitespace().map(str::to_owned).collect()
    }

    /// The command's description, which names the program.
    pub fn description(&self) -> String {
        let program = self.argv().into_iter().next().unwrap_or_default();
        format!(
            "Runs the program `{program}`, declared as `[commands.{}]` in the \
             configuration, with the reader's own authority, in mode `{}`. \
             Returns a job handle at once; the job's result is `exit`, \
             `stdout`, `stderr` and `truncated`. A program that is not \
             there or cannot be started: error 1004, `user.program_missing`.",
            self.name,
            self.mode.name()
        )
    }
}

/// One problem found in the declarations. It never stops the other
/// declarations of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// The 1-based line the problem is on.
    pub line: usize,
    pub message: String,
}

/// The declarations of one file, and the problems in them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declarations {
    /// In the order of the file.
    pub commands: Vec<Declaration>,
    /// The 1-based line of each declaration's table, by name.
    pub lines: std::collections::BTreeMap<String, usize>,
    pub issues: Vec<Issue>,
}

/// The fields of a declaration, in the contract's order.
const FIELDS: [&str; 5] = ["run", "mode", "stdin", "stdout", "timeout"];

impl Mode {
    const CHOICES: [(&'static str, Mode); 3] = [
        ("async", Mode::Async),
        ("filter", Mode::Filter),
        ("foreground", Mode::Foreground),
    ];

    /// The name the configuration gives the mode.
    pub fn name(self) -> &'static str {
        Self::CHOICES
            .iter()
            .find(|(_, mode)| *mode == self)
            .map_or("async", |(name, _)| name)
    }
}

impl Stdin {
    const CHOICES: [(&'static str, Stdin); 3] = [
        ("selection", Stdin::Selection),
        ("document", Stdin::Document),
        ("none", Stdin::None),
    ];
}

impl Stdout {
    const CHOICES: [(&'static str, Stdout); 3] = [
        ("commands", Stdout::Commands),
        ("status", Stdout::Status),
        ("ignore", Stdout::Ignore),
    ];
}

/// The 1-based line of byte offset `at` in `text`.
pub(crate) fn line_of(text: &str, at: usize) -> usize {
    let end = at.min(text.len());
    text.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

/// The entries of `table` in the order of the file.
pub(crate) fn in_file_order<'t, 'i>(
    table: &'t DeTable<'i>,
) -> Vec<(
    &'t Spanned<std::borrow::Cow<'i, str>>,
    &'t Spanned<DeValue<'i>>,
)> {
    let mut entries: Vec<_> = table.iter().collect();
    entries.sort_by_key(|(key, _)| key.span().start);
    entries
}

/// The declarations in the TOML `text` of one configuration file. Text
/// that is not TOML declares nothing and is not reported here: the
/// options loader reports it for the whole file.
pub fn parse(text: &str) -> Declarations {
    parse_table(
        text,
        &Table {
            name: COMMANDS_TABLE,
            label: |name| format!("{COMMANDS_TABLE}.{name}"),
            check: |name, _| {
                if Registry::is_valid_name(&format!("{NAMESPACE}.{name}")) {
                    Check::Valid
                } else {
                    Check::Invalid(format!(
                        "`{COMMANDS_TABLE}.{name}` is not a valid command name: lower-case \
                         letters, digits and underscores, starting with a letter"
                    ))
                }
            },
            values_are_options: false,
        },
    )
}

/// A top-level table of declarations: `[commands.<name>]` or
/// `[hooks."<event>"]`.
pub(crate) struct Table {
    pub(crate) name: &'static str,
    /// How the declaration `name` is written in messages.
    pub(crate) label: fn(&str) -> String,
    /// Whether `name`, whose value is the one given, may be declared.
    pub(crate) check: fn(&str, &DeValue<'_>) -> Check,
    /// A plain value under the table is an option, not a declaration,
    /// and is left to the options loader.
    pub(crate) values_are_options: bool,
}

/// What [`Table::check`] says of a name.
pub(crate) enum Check {
    Valid,
    /// Declared, with this issue reported.
    Warn(String),
    /// Not declared; this issue is reported.
    Invalid(String),
}

/// The declarations under `table` in `text`.
pub(crate) fn parse_table(text: &str, table: &Table) -> Declarations {
    let mut found = Declarations::default();
    let Ok(root) = DeTable::parse(text) else {
        return found;
    };
    let Some((key, value)) = root
        .get_ref()
        .iter()
        .find(|(key, _)| key.get_ref() == table.name)
    else {
        return found;
    };
    let DeValue::Table(entries) = value.get_ref() else {
        found.issues.push(Issue {
            line: line_of(text, key.span().start),
            message: format!("`{0}` must be a table of `[{0}.<name>]` tables", table.name),
        });
        return found;
    };
    for (key, value) in in_file_order(entries) {
        let name = key.get_ref().to_string();
        let label = (table.label)(&name);
        let mut issue = |at: usize, message: String| {
            found.issues.push(Issue {
                line: line_of(text, at),
                message,
            })
        };
        if table.values_are_options && !matches!(value.get_ref(), DeValue::Table(_)) {
            continue;
        }
        match (table.check)(&name, value.get_ref()) {
            Check::Valid => {}
            Check::Warn(message) => issue(key.span().start, message),
            Check::Invalid(message) => {
                issue(key.span().start, message);
                continue;
            }
        }
        let DeValue::Table(fields) = value.get_ref() else {
            issue(
                key.span().start,
                format!("`{label}` must be a table with at least `run`"),
            );
            continue;
        };
        if let Some(declaration) = declaration(&name, &label, key.span().start, fields, &mut issue)
        {
            found.lines.insert(name, line_of(text, key.span().start));
            found.commands.push(declaration);
        }
    }
    found
}

/// The declaration `name`, written `label`, from its table `fields`, or
/// `None` when a problem leaves nothing to run as declared.
fn declaration(
    name: &str,
    label: &str,
    at: usize,
    fields: &DeTable<'_>,
    issue: &mut impl FnMut(usize, String),
) -> Option<Declaration> {
    let mut declaration = Declaration {
        name: name.to_owned(),
        run: String::new(),
        mode: Mode::Async,
        stdin: None,
        stdout: Stdout::Ignore,
        timeout: None,
    };
    let mut usable = true;
    let mut has_run = false;
    for (key, value) in in_file_order(fields) {
        let field = key.get_ref().as_ref();
        let at = value.span().start;
        let string = match value.get_ref() {
            DeValue::String(string) => Some(string.as_ref()),
            _ => None,
        };
        let wrong = |what: &str| format!("`{label}.{field}` must be {what}");
        match field {
            "run" => {
                has_run = true;
                match string.filter(|s| !s.trim().is_empty()) {
                    Some(run) => declaration.run = run.to_owned(),
                    None => {
                        issue(at, wrong("a program and its arguments, not empty"));
                        usable = false;
                    }
                }
            }
            "mode" => match choose(string, &Mode::CHOICES) {
                Some(mode) => declaration.mode = mode,
                None => {
                    issue(at, wrong(&one_of(&Mode::CHOICES)));
                    usable = false;
                }
            },
            "stdin" => match choose(string, &Stdin::CHOICES) {
                Some(stdin) => declaration.stdin = Some(stdin),
                None => {
                    issue(at, wrong(&one_of(&Stdin::CHOICES)));
                    usable = false;
                }
            },
            "stdout" => match choose(string, &Stdout::CHOICES) {
                Some(stdout) => declaration.stdout = stdout,
                None => {
                    issue(at, wrong(&one_of(&Stdout::CHOICES)));
                    usable = false;
                }
            },
            "timeout" => match string.map(|s| (s, parse_duration(s))) {
                Some((timeout, Ok(_))) => declaration.timeout = Some(timeout.to_owned()),
                Some((_, Err(error))) => {
                    issue(at, format!("`{label}.timeout`: {error}"));
                    usable = false;
                }
                None => {
                    issue(at, wrong("a duration in a string, such as \"5s\""));
                    usable = false;
                }
            },
            _ => issue(
                key.span().start,
                format!(
                    "no field `{field}` in `{label}`{} (the fields are {})",
                    meant(field, FIELDS, str::to_owned),
                    FIELDS.join(", ")
                ),
            ),
        }
    }
    if !has_run {
        issue(at, format!("`{label}` has no `run`"));
        usable = false;
    }
    if declaration.mode == Mode::Filter && declaration.timeout.is_none() && usable {
        issue(
            at,
            format!(
                "`{label}` is a filter and has no `timeout`, which a \
                 filter needs (a duration such as \"5s\")"
            ),
        );
        usable = false;
    }
    usable.then_some(declaration)
}

/// `; did you mean `x`?` when `name` is close to one of `known`, with
/// the name as `show` writes it; nothing otherwise. The suggestion
/// comes from `known` only.
pub(crate) fn meant<'a>(
    name: &str,
    known: impl IntoIterator<Item = &'a str>,
    show: impl Fn(&str) -> String,
) -> String {
    codeless_command::did_you_mean(name, known)
        .map(|found| format!("; did you mean `{}`?", show(found)))
        .unwrap_or_default()
}

fn choose<T: Copy>(value: Option<&str>, choices: &[(&str, T)]) -> Option<T> {
    let value = value?;
    choices
        .iter()
        .find(|(name, _)| *name == value)
        .map(|(_, choice)| *choice)
}

fn one_of<T>(choices: &[(&str, T)]) -> String {
    let names: Vec<String> = choices
        .iter()
        .map(|(name, _)| format!("\"{name}\""))
        .collect();
    format!("one of {}", names.join(", "))
}

/// The declarations in effect from those of every layer, lowest first:
/// a later layer's declaration replaces an earlier one of the same
/// name. Sorted by name.
pub fn merge(layers: impl IntoIterator<Item = Vec<Declaration>>) -> Vec<Declaration> {
    let mut by_name = std::collections::BTreeMap::new();
    for declaration in layers.into_iter().flatten() {
        by_name.insert(declaration.name.clone(), declaration);
    }
    by_name.into_values().collect()
}
