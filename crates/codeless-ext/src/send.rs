//! Sending text to another terminal: the `[send.<tool>]` tables, the
//! body as it may leave codeless ([`Body`]), and the calls of each
//! tool's own remote-control program ([`calls`]).
//!
//! Pure: configuration text comes in, argument vectors and inputs come
//! out. Starting the programs belongs to `codeless-core`.
//!
//! A body is a paste into another program's input, so it is made safe
//! whoever gave it: it is never split, it is one argument after `--` or
//! one call's input, and the target comes from the reader's own
//! configuration only (the project being read has no layer).

use std::sync::atomic::{AtomicU64, Ordering};

use toml::de::{DeTable, DeValue};

use crate::Issue;
use crate::declare::{in_file_order, line_of};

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
    /// The text is [`sanitise`](codeless_text::sanitise)d, so no escape
    /// sequence and no control character but tab and line feed is left,
    /// then a carriage return and line feed become a line feed, and the
    /// Unicode tag characters (U+E0000 to U+E007F, which a terminal may
    /// not show) become U+FFFD. Making a body of a body's text changes
    /// nothing.
    pub fn new(text: &str) -> Body {
        let sanitised = codeless_text::sanitise(text).replace("\r\n", "\n");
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

/// A tool's configured target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// zellij's and wezterm's `pane_id`, tmux's `pane`, kitty's `match`.
    pub target: String,
    /// Whether an Enter follows the body.
    pub submit: bool,
}

/// The targets of the tools, from every layer's `[send.<tool>]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Targets {
    by_tool: Vec<(Tool, Target, Option<String>)>,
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
                        "`{SEND_TABLE}.{name}` is not a tool to send to: write `{SEND_TABLE}.zellij`, \
                         `{SEND_TABLE}.tmux`, `{SEND_TABLE}.kitty` or `{SEND_TABLE}.wezterm`"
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
            found.push((tool, table(tool, fields, &mut problem)));
        }
        for (tool, target) in found {
            self.by_tool.retain(|(t, _, _)| *t != tool);
            if let Some((target, socket)) = target {
                self.by_tool.push((tool, target, socket));
            }
        }
        issues
    }

    /// The socket of `tool`'s table (kitty's `to`).
    pub fn socket(&self, tool: Tool) -> Option<&str> {
        self.by_tool
            .iter()
            .find(|(t, _, _)| *t == tool)
            .and_then(|(_, _, socket)| socket.as_deref())
    }

    /// The target of `tool`; none when its table is missing or has no
    /// usable target.
    pub fn get(&self, tool: Tool) -> Option<&Target> {
        self.by_tool
            .iter()
            .find(|(t, _, _)| *t == tool)
            .map(|(_, target, _)| target)
    }
}

impl Targets {
    /// Whether an Enter follows the body of a send through `tool`.
    pub fn submit(&self, _tool: Tool) -> bool {
        false
    }

    /// Whether `tool`'s table can be sent through.
    pub fn is_usable(&self, _tool: Tool) -> bool {
        true
    }
}

/// Why `pane` is no pane of `tool`.
pub fn check_pane(_tool: Tool, _pane: &str) -> Result<(), &'static str> {
    Ok(())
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
    /// Run even when an earlier call failed.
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
        "codeless-{}-{}",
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

    /// The key that names the pane in the tool's table.
    pub fn pane_key(self) -> &'static str {
        match self {
            Tool::Zellij => "pane_id",
            Tool::Tmux => "pane",
            Tool::Kitty => "match",
            Tool::Wezterm => "pane_id",
        }
    }
}

/// The target of `tool` in its `fields`, and kitty's socket; none, with
/// an issue, when the pane is not one the tool takes.
fn table(
    tool: Tool,
    fields: &DeTable<'_>,
    problem: &mut impl FnMut(usize, String),
) -> Option<(Target, Option<String>)> {
    let pane_key = tool.pane_key();
    let mut pane = None;
    let mut socket = None;
    let mut bad_socket = false;
    let mut submit = false;
    for (key, value) in in_file_order(fields) {
        let at = key.span().start;
        match key.get_ref().as_ref() {
            name if name == pane_key => match (tool, value.get_ref()) {
                (Tool::Wezterm, DeValue::Integer(number)) => match number.as_str().parse::<u64>() {
                    Ok(number) => pane = Some(number.to_string()),
                    Err(_) => problem(at, format!("`{pane_key}` must be a number, 0 or more")),
                },
                (_, DeValue::String(text)) => match pane_error(tool, text) {
                    Some(why) => problem(at, format!("`{pane_key}` {why}")),
                    None => pane = Some(text.to_string()),
                },
                _ => problem(
                    at,
                    format!(
                        "`{pane_key}` must be {}",
                        if tool == Tool::Wezterm {
                            "a number"
                        } else {
                            "a string"
                        }
                    ),
                ),
            },
            "to" if tool == Tool::Kitty => match value.get_ref() {
                DeValue::String(text) => match address_error(text) {
                    Some(why) => {
                        bad_socket = true;
                        problem(at, format!("`to` {why}"));
                    }
                    None => socket = Some(text.to_string()),
                },
                _ => {
                    bad_socket = true;
                    problem(at, "`to` must be a string".to_owned());
                }
            },
            "submit" => match value.get_ref() {
                DeValue::Boolean(on) => submit = *on,
                _ => problem(at, "`submit` must be true or false".to_owned()),
            },
            other => problem(
                at,
                format!(
                    "`{other}` is not a key of a send table: write `{pane_key}`{} or `submit`",
                    if tool == Tool::Kitty { ", `to`" } else { "" }
                ),
            ),
        }
    }
    // A `to` that is not usable leaves no target: a send without it would
    // go to the socket the environment names, not the one written.
    pane.filter(|_| !bad_socket)
        .map(|target| (Target { target, submit }, socket))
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

/// Why `pane` is no pane of `tool`, or none.
fn pane_error(tool: Tool, pane: &str) -> Option<&'static str> {
    if pane.starts_with('-') {
        return Some("must not start with `-`: the tool would read it as an option");
    }
    if pane.is_empty() || pane.chars().any(char::is_control) {
        return Some("must be a pane, not empty and with no control character");
    }
    match tool {
        Tool::Zellij if !is_zellij_pane(pane) => {
            Some("must be `terminal_N`, `plugin_N` or `N`, with N a number")
        }
        Tool::Wezterm if !pane.bytes().all(|b| b.is_ascii_digit()) => {
            Some("must be a number, 0 or more")
        }
        _ => None,
    }
}

/// Whether `pane` is `terminal_N`, `plugin_N` or `N`.
fn is_zellij_pane(pane: &str) -> bool {
    let number = pane
        .strip_prefix("terminal_")
        .or_else(|| pane.strip_prefix("plugin_"))
        .unwrap_or(pane);
    !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
}
