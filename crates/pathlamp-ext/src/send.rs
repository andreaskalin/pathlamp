//! Sending text to another terminal: the `[send.<tool>]` tables, the
//! body as it may leave pathlamp ([`Body`]), the check of a pane given
//! as a string ([`check_pane`]) and the calls of each tool's own
//! remote-control program ([`calls`]).
//!
//! Pure: configuration text comes in, argument vectors and inputs come
//! out. Starting the programs belongs to `pathlamp-core`.
//!
//! A body is a paste into another program's input, so it is made safe
//! whoever gave it: it is never split, it is one argument after `--` or
//! one call's input, and the pane is one argument after its flag, chosen
//! by the reader for the running viewer: no file names a pane, and the
//! tables hold `submit` (and kitty's `to`) only.

use std::sync::atomic::{AtomicU64, Ordering};

use toml::de::{DeTable, DeValue};

use crate::Issue;
use crate::declare::{in_file_order, line_of, meant};

/// The top-level table that holds the targets (`[send.<tool>]`) and the
/// templates (`[send.templates.<name>]`, which are not read here).
const SEND_TABLE: &str = "send";

/// The table of the instruction templates, skipped here.
const TEMPLATES: &str = "templates";

/// The most bytes a body may have.
pub const MAX_BYTES: usize = 65536;

/// The text of one send, made safe to paste into another program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body(String);

impl Body {
    /// The body of `text`.
    ///
    /// The text is [`sanitise`](pathlamp_text::sanitise)d, so no escape
    /// sequence and no control character but tab and line feed is left,
    /// then a carriage return and line feed become a line feed, and the
    /// Unicode tag characters (U+E0000 to U+E007F, which a terminal may
    /// not show) become U+FFFD. Making a body of a body's text changes
    /// nothing.
    pub fn new(text: &str) -> Body {
        let sanitised = pathlamp_text::sanitise(text).replace("\r\n", "\n");
        Body(
            sanitised
                .chars()
                .map(|c| {
                    if ('\u{e0000}'..='\u{e007f}').contains(&c) {
                        '\u{fffd}'
                    } else {
                        c
                    }
                })
                .collect(),
        )
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A tool a send goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tool {
    Zellij,
    Tmux,
    Kitty,
    Wezterm,
}

/// Where one send goes: the pane and whether an Enter follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The pane, as [`check_pane`] accepts it for the tool.
    pub target: String,
    /// Whether an Enter follows the body.
    pub submit: bool,
}

/// What a `[send.<tool>]` table holds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Table {
    tool: Tool,
    submit: bool,
    /// kitty's `to`.
    socket: Option<String>,
    /// False when `to` is written and not usable: a send without it
    /// would go to the socket the environment names, not the one
    /// written.
    usable: bool,
}

/// The `[send.<tool>]` tables of every layer: `submit`, and kitty's
/// `to`. They name no pane.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Targets {
    by_tool: Vec<Table>,
}

impl Targets {
    /// Applies the `[send.<tool>]` tables in the TOML `file`, a later
    /// file's replacing an earlier's per tool; returns the problems
    /// found, with their lines.
    pub fn apply(&mut self, file: &str) -> Vec<Issue> {
        let mut issues = Vec::new();
        let Ok(root) = DeTable::parse(file) else {
            return issues;
        };
        let Some((key, value)) = root
            .get_ref()
            .iter()
            .find(|(key, _)| key.get_ref() == SEND_TABLE)
        else {
            return issues;
        };
        let mut problem = |at: usize, message: String| {
            issues.push(Issue {
                line: line_of(file, at),
                message,
            })
        };
        let DeValue::Table(tools) = value.get_ref() else {
            problem(
                key.span().start,
                format!("`{SEND_TABLE}` must be a table of `[{SEND_TABLE}.<tool>]` tables"),
            );
            return issues;
        };
        let mut found = Vec::new();
        for (key, value) in in_file_order(tools) {
            let name = key.get_ref().as_ref();
            if name == TEMPLATES {
                continue;
            }
            let Some(tool) = Tool::named(name) else {
                problem(
                    key.span().start,
                    format!(
                        "`{SEND_TABLE}.{name}` is not a tool to send to{}: write `{SEND_TABLE}.zellij`, \
                         `{SEND_TABLE}.tmux`, `{SEND_TABLE}.kitty` or `{SEND_TABLE}.wezterm`",
                        meant(name, Tool::ALL.map(Tool::table), |m| format!(
                            "{SEND_TABLE}.{m}"
                        ))
                    ),
                );
                continue;
            };
            let DeValue::Table(fields) = value.get_ref() else {
                problem(
                    key.span().start,
                    format!("`{SEND_TABLE}.{name}` must be a table"),
                );
                continue;
            };
            found.push(table(tool, fields, &mut problem));
        }
        for table in found {
            self.by_tool.retain(|t| t.tool != table.tool);
            self.by_tool.push(table);
        }
        issues
    }

    fn table(&self, tool: Tool) -> Option<&Table> {
        self.by_tool.iter().find(|t| t.tool == tool)
    }

    /// The socket of `tool`'s table (kitty's `to`).
    pub fn socket(&self, tool: Tool) -> Option<&str> {
        self.table(tool).and_then(|t| t.socket.as_deref())
    }

    /// Whether an Enter follows the body of a send through `tool`;
    /// false when the tool has no table.
    pub fn submit(&self, tool: Tool) -> bool {
        self.table(tool).is_some_and(|t| t.submit)
    }

    /// Whether `tool`'s table can be sent through: true when there is
    /// none, false when it holds a `to` that is no address.
    pub fn is_usable(&self, tool: Tool) -> bool {
        self.table(tool).is_none_or(|t| t.usable)
    }
}

/// Why `pane` is no pane of `tool`: it starts with `-` (the tool would
/// read it as an option), is empty or holds a control character, or, for
/// zellij, is not `terminal_N`, `plugin_N` or `N`, or, for wezterm, is
/// not a number.
pub fn check_pane(tool: Tool, pane: &str) -> Result<(), &'static str> {
    if pane.starts_with('-') {
        return Err("must not start with `-`: the tool would read it as an option");
    }
    if pane.is_empty() || pane.chars().any(char::is_control) {
        return Err("must be a pane, not empty and with no control character");
    }
    match tool {
        Tool::Zellij if !is_zellij_pane(pane) => {
            Err("must be `terminal_N`, `plugin_N` or `N`, with N a number")
        }
        Tool::Wezterm if !pane.bytes().all(|b| b.is_ascii_digit()) => {
            Err("must be a number, 0 or more")
        }
        _ => Ok(()),
    }
}

/// What a call is given on its standard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Nothing,
    Body(Body),
    /// The submit's carriage return.
    Return,
}

/// One program to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The program first.
    pub argv: Vec<String>,
    pub input: Input,
    /// Run only when the send did not come to its end: it removes what the
    /// calls before it left.
    pub cleanup: bool,
}

/// The calls of one send of `body` to `target` through `tool`, in
/// order. `buffer` names tmux's paste buffer for this send.
pub fn calls(tool: Tool, target: &Target, body: &Body, buffer: &str) -> Vec<Call> {
    calls_to(tool, target, body, buffer, None)
}

/// Like [`calls`], with kitty's socket `to` (`--to`) when there is one.
pub fn calls_to(
    tool: Tool,
    target: &Target,
    body: &Body,
    buffer: &str,
    to: Option<&str>,
) -> Vec<Call> {
    let pane = target.target.as_str();
    let call = |words: &[&str], input: Input, cleanup: bool| Call {
        argv: words.iter().map(|w| (*w).to_owned()).collect(),
        input,
        cleanup,
    };
    let plain = |words: &[&str]| call(words, Input::Nothing, false);
    match tool {
        Tool::Zellij => {
            let mut calls = vec![plain(&[
                "zellij",
                "action",
                "paste",
                "--pane-id",
                pane,
                "--",
                body.as_str(),
            ])];
            if target.submit {
                calls.push(plain(&[
                    "zellij",
                    "action",
                    "write",
                    "--pane-id",
                    pane,
                    "13",
                ]));
            }
            calls
        }
        Tool::Tmux => {
            let mut calls = vec![
                call(
                    &["tmux", "load-buffer", "-b", buffer, "-"],
                    Input::Body(body.clone()),
                    false,
                ),
                plain(&["tmux", "paste-buffer", "-p", "-d", "-b", buffer, "-t", pane]),
            ];
            if target.submit {
                calls.push(plain(&["tmux", "send-keys", "-t", pane, "Enter"]));
            }
            calls.push(call(
                &["tmux", "delete-buffer", "-b", buffer],
                Input::Nothing,
                true,
            ));
            calls
        }
        Tool::Kitty => {
            let mut head = vec!["kitten", "@"];
            if let Some(to) = to {
                head.extend(["--to", to]);
            }
            let send_text = |tail: &[&str], input: Input| {
                let mut words = head.clone();
                words.extend(["send-text", "--match", pane]);
                words.extend(tail);
                call(&words, input, false)
            };
            let mut calls = vec![send_text(
                &["--bracketed-paste", "enable", "--stdin"],
                Input::Body(body.clone()),
            )];
            if target.submit {
                calls.push(send_text(&["--stdin"], Input::Return));
            }
            calls
        }
        Tool::Wezterm => {
            let mut calls = vec![call(
                &["wezterm", "cli", "send-text", "--pane-id", pane],
                Input::Body(body.clone()),
                false,
            )];
            if target.submit {
                calls.push(call(
                    &[
                        "wezterm",
                        "cli",
                        "send-text",
                        "--no-paste",
                        "--pane-id",
                        pane,
                    ],
                    Input::Return,
                    false,
                ));
            }
            calls
        }
    }
}

/// A name for one send's tmux paste buffer, new each time: tmux's
/// buffers are the server's, shared by every send into it.
pub fn buffer_name() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "pathlamp-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

impl Tool {
    /// Every tool a send goes through.
    pub const ALL: [Tool; 4] = [Tool::Zellij, Tool::Tmux, Tool::Kitty, Tool::Wezterm];

    /// The tool a table is named for.
    pub fn named(name: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.table() == name)
    }

    /// The name of the tool's `[send.<tool>]` table.
    pub fn table(self) -> &'static str {
        match self {
            Tool::Zellij => "zellij",
            Tool::Tmux => "tmux",
            Tool::Kitty => "kitty",
            Tool::Wezterm => "wezterm",
        }
    }
}

/// The table of `tool` in its `fields`.
fn table(tool: Tool, fields: &DeTable<'_>, problem: &mut impl FnMut(usize, String)) -> Table {
    let mut socket = None;
    let mut usable = true;
    let mut submit = false;
    for (key, value) in in_file_order(fields) {
        let at = key.span().start;
        match key.get_ref().as_ref() {
            "to" if tool == Tool::Kitty => match value.get_ref() {
                DeValue::String(text) => match address_error(text) {
                    Some(why) => {
                        usable = false;
                        problem(at, format!("`to` {why}"));
                    }
                    None => socket = Some(text.to_string()),
                },
                _ => {
                    usable = false;
                    problem(at, "`to` must be a string".to_owned());
                }
            },
            "submit" => match value.get_ref() {
                DeValue::Boolean(on) => submit = *on,
                _ => problem(at, "`submit` must be true or false".to_owned()),
            },
            other => {
                let keys: &[&str] = if tool == Tool::Kitty {
                    &["submit", "to"]
                } else {
                    &["submit"]
                };
                problem(
                    at,
                    format!(
                        "`{other}` is not a key of a send table{}: write `submit`{}; the pane is \
                         chosen with `user.send_pane`, not in a file",
                        meant(other, keys.iter().copied(), str::to_owned),
                        if tool == Tool::Kitty { " or `to`" } else { "" }
                    ),
                )
            }
        }
    }
    Table {
        tool,
        submit,
        socket,
        usable,
    }
}

/// Why `address` is no address kitty is reached at, or none.
fn address_error(address: &str) -> Option<&'static str> {
    if address.starts_with('-') {
        return Some("must not start with `-`: the tool would read it as an option");
    }
    if address.is_empty() || address.chars().any(char::is_control) {
        return Some("must be an address, not empty and with no control character");
    }
    None
}

/// Whether `pane` is `terminal_N`, `plugin_N` or `N`.
fn is_zellij_pane(pane: &str) -> bool {
    let number = pane
        .strip_prefix("terminal_")
        .or_else(|| pane.strip_prefix("plugin_"))
        .unwrap_or(pane);
    !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
}
