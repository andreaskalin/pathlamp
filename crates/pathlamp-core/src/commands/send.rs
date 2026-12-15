//! `user.send_zellij`, `user.send_tmux`, `user.send_kitty` and
//! `user.send_wezterm`: a text sent as a bracketed paste to a pane,
//! through the tool's own remote-control program. The pane is chosen
//! for the running viewer with `user.send_pane`, kept in memory only,
//! or given to one send as `pane`; no file names it, and no pane is an
//! error, never a guess. The `[send.<tool>]` tables, read by
//! `pathlamp-ext` from every configuration file and again on
//! `config.reload`, hold `submit` (and kitty's `to`); a layer from the
//! project being read does not exist, so they are only ever the
//! reader's own.
//!
//! What is sent is a [`Body`], made safe whoever gave the text, and it
//! is never split: one argument after `--`, or one call's input. The
//! calls run as a job ([`run_calls`]); a refusal that needs no program
//! (no pane, a pane that is none, no text, a text too long) starts
//! nothing.
//!
//! `user.send` chooses: it reads the selection (`sel.get`), renders the
//! template with it and the document's values, and sends the result
//! through `user.send_<target>`, whose [`Body`] alone makes it safe. The
//! target and the template default to the last used in the session, the
//! target else the only tool with a pane set. Its parameter schema
//! enumerates the four tools and the template names, so that
//! `prompt.complete` offers them.
//!
//! Shipped in the `user` namespace (`user::SHIPPED`): a declaration
//! `[commands.send_zellij]` replaces one.

use std::path::Path;

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_ext::panes::{self, Unreadable, Verdict};
use pathlamp_ext::send::{
    Body, MAX_BYTES, Target, Targets, Tool, buffer_name, calls_to, check_pane,
};
use pathlamp_ext::templates::{Fill, Templates, render};
use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::doc::DocInfo;
use super::editor::Lookup;
use super::fs::{default_root, home_dir};
use super::open::Open;
use super::refresh_discovery;
use super::search::{Entry, results_document};
use super::user::{Flow, Inspect, is_declared, run_calls, run_calls_inspecting};
use crate::config_files::{ConfigIssue, ConfigLoad};
use crate::jobs::{Handle, Jobs, number};
use crate::watch::has_file;

/// What the sending commands work on: the tables and the templates in
/// effect, the pane of each tool (set with `user.send_pane`, never
/// read from a file, and kept through `config.reload`), and the target
/// and template the last send of this session used (never written to
/// disk).
struct SendTargets {
    targets: Targets,
    templates: Templates,
    panes: Vec<(Tool, String)>,
    /// The command the paired zellij pane ran when it was paired.
    recorded: Option<String>,
    last_target: Option<Tool>,
    last_template: Option<String>,
}

impl Default for SendTargets {
    fn default() -> Self {
        SendTargets {
            targets: Targets::default(),
            templates: Templates::shipped(),
            panes: Vec::new(),
            recorded: None,
            last_target: None,
            last_template: None,
        }
    }
}

/// A pane as a parameter: a string, or a number, which is what
/// `pathlamp ctl pane=7` gives for a wezterm pane or a bare zellij id.
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum Pane {
    Text(String),
    Number(i64),
}

impl Pane {
    fn into_text(self) -> String {
        match self {
            Pane::Text(text) => text,
            Pane::Number(number) => number.to_string(),
        }
    }

    fn to_text(&self) -> String {
        match self {
            Pane::Text(text) => text.clone(),
            Pane::Number(number) => number.to_string(),
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct Params {
    /// The text to send, as a bracketed paste. Made safe first: no
    /// escape sequence and no control character but tab and line feed
    /// reaches the pane.
    text: String,
    /// The pane this one send goes to; default the pane `user.send_pane`
    /// set for the tool.
    pane: Option<Pane>,
}

/// The slot for the lookup of `KITTY_LISTEN_ON`, by default the
/// process's environment. A test replaces it, so that it neither sets
/// its own environment nor depends on the one it was started in.
pub struct SendEnv(Lookup);

impl Default for SendEnv {
    fn default() -> Self {
        SendEnv(Box::new(|name| std::env::var_os(name)))
    }
}

impl SendEnv {
    /// Makes `lookup` the one the commands read the variables through.
    pub fn install(&mut self, lookup: Lookup) {
        self.0 = lookup;
    }

    /// The variable `name`, when it is set, UTF-8 and not empty.
    fn get(&self, name: &str) -> Option<String> {
        (self.0)(name)
            .and_then(|value| value.into_string().ok())
            .filter(|value| !value.is_empty())
    }
}

/// Registers `user.send_<tool>`, and the targets' slot the first time.
/// Called again when a declaration of the same name is removed.
fn register_tool(
    registry: &mut Registry,
    tool: Tool,
    name: &'static str,
    description: &'static str,
) -> Result<(), RegisterError> {
    ensure_slot(registry)?;
    registry.register_with_context(
        CommandSpec::new(name, Layer::Session, Stability::Unstable, description),
        move |ctx: &mut Context<'_, SendTargets>, params: Params| {
            send(
                ctx,
                tool,
                name,
                &params.text,
                params.pane.map(Pane::into_text).as_deref(),
            )
        },
    )
}

fn ensure_slot(registry: &mut Registry) -> Result<(), RegisterError> {
    if registry.state::<SendTargets>().is_none() {
        registry.insert_state(SendTargets::default())?;
    }
    if registry.state::<SendEnv>().is_none() {
        registry.insert_state(SendEnv::default())?;
    }
    Ok(())
}

/// Registers `user.send_zellij`.
pub(super) fn register_zellij(registry: &mut Registry) -> Result<(), RegisterError> {
    register_tool(
        registry,
        Tool::Zellij,
        "user.send_zellij",
        "Sends `text` to the zellij pane `pane` names (`terminal_N`, `plugin_N` or `N`), else \
         the pane `user.send_pane` set for zellij in this session, as a bracketed paste: \
         `zellij action paste`, the text one argument. The text is made safe first: no escape \
         sequence and no control character but tab and line feed reaches the pane. With \
         `submit = true` in `[send.zellij]` a carriage return follows as a call of its own. A \
         pane whose program has not turned bracketed paste on runs each line. Before the paste, \
         in the same job, the panes are listed (as `user.send_panes`): the pane must be there, a \
         terminal pane that has not exited and not the viewer's own (1004 `send.pane_gone`), \
         and for the paired pane its command must be the one recorded when it was paired (1004 \
         `send.pane_changed`, `data` `recorded` and `now`); a send with its own `pane` gets the \
         first check only; a list that fails or cannot be read ends the send (1004 \
         `send.panes_unreadable`), and nothing is pasted then. Returns a job \
         handle; the job's result is `exit`, `stdout`, `stderr` and `truncated` of the call that \
         ended the send, and a nonzero exit is not an error. Error 1001 `send.invalid_pane`; \
         1002 `send.empty`; 1003 `send.too_long` (data: `bytes`, `limit`); 1004 `send.no_target` \
         when no pane is set and none is given (nothing is started), 1004 `user.program_missing` \
         when `zellij` is not on PATH; 1005 `user.timeout` when the send takes over 10 s.",
    )
}

/// Registers `user.send_tmux`.
pub(super) fn register_tmux(registry: &mut Registry) -> Result<(), RegisterError> {
    register_tool(
        registry,
        Tool::Tmux,
        "user.send_tmux",
        "Sends `text` to the tmux pane `pane` names (what `tmux -t` takes), else the pane \
         `user.send_pane` set for tmux in this session, as a bracketed paste: `tmux load-buffer` \
         of a buffer of its own, the text on its input, then `tmux paste-buffer -p -d`, which \
         deletes the buffer; when the paste fails the buffer is deleted by a call of its own. \
         The text is made safe first: no escape sequence and no control character but tab and \
         line feed reaches the pane. With `submit = true` in `[send.tmux]` an Enter follows as a \
         call of its own. A pane whose program has not turned bracketed paste on runs each \
         line. Returns a job handle; the job's result is `exit`, `stdout`, `stderr` and \
         `truncated` of the call that ended the send, and a nonzero exit is not an error. Error \
         1001 `send.invalid_pane`; 1002 `send.empty`; 1003 `send.too_long` (data: `bytes`, \
         `limit`); 1004 `send.no_target` when no pane is set and none is given (nothing is \
         started), 1004 `user.program_missing` when `tmux` is not on PATH; 1005 `user.timeout` \
         when the send takes over 10 s.",
    )
}

/// Registers `user.send_kitty`.
pub(super) fn register_kitty(registry: &mut Registry) -> Result<(), RegisterError> {
    register_tool(
        registry,
        Tool::Kitty,
        "user.send_kitty",
        "Sends `text` to the kitty windows `pane` names (a `--match` expression, `id:N`; a \
         pattern may match more than one window), else the pane `user.send_pane` set for kitty \
         in this session, as a bracketed paste: `kitten @ [--to ADDR] send-text --match MATCH \
         --bracketed-paste enable --stdin`, the text on its input. kitty is reached over a \
         socket only: ADDR is `[send.kitty] to`, or, when that is not written, `kitten` reads \
         `KITTY_LISTEN_ON` itself and no `--to` is passed. The text is made safe first: no \
         escape sequence and no control character but tab and line feed reaches the window. With \
         `submit = true` in `[send.kitty]` a carriage return follows as a call of its own. \
         Returns a job handle; the job's result is `exit`, `stdout`, `stderr` and `truncated` of \
         the call that ended the send, and a nonzero exit is not an error. Error 1001 \
         `send.invalid_pane`; 1002 `send.empty`; 1003 `send.too_long` (data: `bytes`, `limit`); \
         1004 `send.no_target` when no pane is set and none is given, or `to` is not an address \
         (nothing is started), 1004 `send.kitty_no_socket` with neither `to` nor \
         `KITTY_LISTEN_ON` (nothing is started), 1004 `user.program_missing` when `kitten` is \
         not on PATH; 1005 `user.timeout` when the send takes over 10 s.",
    )
}

/// Registers `user.send_wezterm`.
pub(super) fn register_wezterm(registry: &mut Registry) -> Result<(), RegisterError> {
    register_tool(
        registry,
        Tool::Wezterm,
        "user.send_wezterm",
        "Sends `text` to the wezterm pane `pane` names (a number), else the pane \
         `user.send_pane` set for wezterm in this session, as a paste: `wezterm cli send-text \
         --pane-id N`, the text on its input. The text is made safe first: no escape sequence \
         and no control character but tab and line feed reaches the pane. With `submit = true` \
         in `[send.wezterm]` a carriage return follows as `wezterm cli send-text --no-paste \
         --pane-id N`, a call of its own. Returns a job handle; the job's result is `exit`, \
         `stdout`, `stderr` and `truncated` of the call that ended the send, and a nonzero exit \
         is not an error. Error 1001 `send.invalid_pane`; 1002 `send.empty`; 1003 \
         `send.too_long` (data: `bytes`, `limit`); 1004 `send.no_target` when no pane is set and \
         none is given (nothing is started), 1004 `user.program_missing` when `wezterm` is not \
         on PATH; 1005 `user.timeout` when the send takes over 10 s.",
    )
}

const SEND_PANE: &str = "user.send_pane";

#[derive(Deserialize, JsonSchema)]
struct PaneParams {
    /// The tool: `zellij`, `tmux`, `kitty` or `wezterm`.
    tool: Option<String>,
    /// The pane its sends go to in this session: zellij `terminal_N`,
    /// `plugin_N` or `N`; tmux what `-t` takes; kitty a `--match`
    /// expression; wezterm a number.
    pane: Option<Pane>,
}

#[derive(Serialize, JsonSchema)]
struct PaneOf {
    tool: String,
    /// The pane, or null when the tool has none.
    pane: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct Panes {
    /// Every tool with a pane set.
    panes: Vec<PaneOf>,
}

/// Registers `user.send_pane`.
pub(super) fn register_pane(registry: &mut Registry) -> Result<(), RegisterError> {
    ensure_slot(registry)?;
    registry.register_with_context(
        CommandSpec::new(
            SEND_PANE,
            Layer::Session,
            Stability::Unstable,
            "Sets the pane the sends of one tool go to in this session (`tool` and `pane`), \
             replacing an earlier one; it is kept in memory only, never in a file, and is gone \
             when the viewer quits. For zellij, setting a pane is a job: it lists the panes of the \
             viewer's own session and pairs only a terminal pane that is there, has not exited and \
             is not the viewer's own (`ZELLIJ_PANE_ID`), recording its command; the job's result \
             is `tool`, `pane`, `command` and `directory`; 1004 `send.pane_gone`, 1001 \
             `send.own_pane`, 1004 `send.panes_unreadable`, and nothing is set then. With `tool` \
             alone it returns that tool's pane, or null; \
             with neither it returns `panes`, every tool with a pane set. The pane is checked as \
             a send checks it: empty, starting with `-`, with a control character, a zellij id \
             of another shape or a wezterm pane that is no number is 1001 `send.invalid_pane` \
             and nothing is set; an unknown `tool` is 1001 `send.unknown_target`. A send to a \
             tool with no pane set and no `pane` is 1004 `send.no_target`.",
        ),
        |ctx: &mut Context<'_, SendTargets>, params: PaneParams| pane_command(ctx, params),
    )
}

fn pane_command(ctx: &mut Context<'_, SendTargets>, params: PaneParams) -> Result<Value, Error> {
    let slot = ctx.state_mut();
    let Some(name) = params.tool else {
        if params.pane.is_some() {
            return Err(Error::invalid_params(
                "send.pane_without_tool",
                format!("`{SEND_PANE}`: `pane` needs a `tool`"),
            ));
        }
        let panes = Tool::ALL
            .into_iter()
            .filter_map(|tool| {
                slot.pane(tool).map(|pane| PaneOf {
                    tool: tool.table().to_owned(),
                    pane: Some(pane.to_owned()),
                })
            })
            .collect();
        return Ok(json!(Panes { panes }));
    };
    let tool = Tool::named(&name).ok_or_else(|| unknown_target(&name))?;
    if let Some(pane) = params.pane.map(Pane::into_text) {
        checked_pane(SEND_PANE, tool, &pane)?;
        if tool == Tool::Zellij {
            return pair_zellij(ctx, pane);
        }
        slot.panes.retain(|(t, _)| *t != tool);
        slot.panes.push((tool, pane));
    }
    Ok(json!(PaneOf {
        tool: name,
        pane: slot.pane(tool).map(str::to_owned),
    }))
}

/// The viewer's own zellij pane number, `ZELLIJ_PANE_ID`.
fn own_pane(registry: &Registry) -> Option<String> {
    registry
        .state::<SendEnv>()
        .and_then(|env| env.get("ZELLIJ_PANE_ID"))
}

/// The number `pane` (`terminal_N` or `N`) names; `None` for any other.
fn terminal_number(pane: &str) -> Option<u64> {
    let digits = pane.strip_prefix("terminal_").unwrap_or(pane);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// 1004 for a list that cannot be read.
fn unreadable(name: &str, why: &Unreadable) -> Error {
    let message = match why {
        Unreadable::TooLong => format!("`{name}`: the pane list is over {} bytes", panes::LIMIT),
        Unreadable::NotExpected => format!("`{name}`: the pane list is not the JSON expected"),
    };
    Error::unavailable("send.panes_unreadable", message)
}

fn pane_gone(name: &str, pane: &str) -> Error {
    Error::unavailable(
        "send.pane_gone",
        format!(
            "`{name}`: {pane} is no terminal pane of this zellij session that is running, or it \
             is the viewer's own; list the panes with `user.send_panes`"
        ),
    )
    .with_data("pane", pane.into())
}

fn pane_changed(name: &str, pane: &str, recorded: String, now: String) -> Error {
    Error::unavailable(
        "send.pane_changed",
        format!(
            "`{name}`: {pane} ran `{recorded}` when it was paired and now runs `{now}`; pair \
             it again with `{SEND_PANE} tool=zellij pane=...`"
        ),
    )
    .with_data("pane", pane.into())
    .with_data("recorded", recorded.into())
    .with_data("now", now.into())
}

/// The list inspection of a pairing: finds `pane`, and ends the job
/// with its tool, id, command and directory.
fn pairing(pane: String, own: Option<String>) -> Inspect {
    Inspect {
        limit: panes::LIMIT + 1,
        look: Box::new(move |finished| {
            let listed = panes::parse_zellij(&finished.stdout.bytes, own.as_deref())
                .map_err(|why| unreadable(SEND_PANE, &why))?;
            let found = panes::find(&listed, &pane).ok_or_else(|| pane_gone(SEND_PANE, &pane))?;
            Ok(Flow::Done(json!({
                "tool": "zellij",
                "pane": found.id,
                "command": found.command,
                "directory": found.directory,
            })))
        }),
    }
}

/// Pairs with the zellij pane `pane`: a job that lists the panes and
/// sets the pane, with its command recorded, only when the pane is
/// there.
fn pair_zellij(ctx: &mut Context<'_, SendTargets>, pane: String) -> Result<Value, Error> {
    let own = own_pane(ctx.registry_mut());
    if let (Some(wanted), Some(mine)) = (terminal_number(&pane), own.as_deref())
        && Some(wanted) == terminal_number(mine)
    {
        return Err(Error::not_found(
            "send.own_pane",
            format!("`{SEND_PANE}`: {pane} is the pane the viewer runs in"),
        ));
    }
    let handle = run_calls_inspecting(
        ctx.registry_mut(),
        vec![panes::list_call()],
        SEND_PANE,
        Some(pairing(pane, own)),
    )?;
    after(ctx.registry_mut(), &handle, |registry, result| {
        let (Some(pane), Some(command)) = (
            result["pane"].as_str().map(str::to_owned),
            result["command"].as_str().map(str::to_owned),
        ) else {
            return result;
        };
        if let Some(slot) = registry.state_mut::<SendTargets>() {
            slot.panes.retain(|(t, _)| *t != Tool::Zellij);
            slot.panes.push((Tool::Zellij, pane));
            slot.recorded = Some(command);
        }
        result
    });
    Ok(json!(handle))
}

/// Leaves `follow` to run on the main thread with the job's result.
fn after(
    registry: &mut Registry,
    handle: &Handle,
    follow: impl FnOnce(&mut Registry, Value) -> Value + Send + 'static,
) {
    if let (Some(started), Some(jobs)) = (number(&handle.job), registry.state_mut::<Jobs>()) {
        jobs.after(started, Box::new(follow));
    }
}

const SEND_PANES: &str = "user.send_panes";

#[derive(Deserialize, JsonSchema)]
struct ListParams {
    /// The tool whose panes are listed: `zellij`. Default: the
    /// multiplexer the viewer runs in (`ZELLIJ` set).
    tool: Option<String>,
}

/// Registers `user.send_panes`.
pub(super) fn register_panes(registry: &mut Registry) -> Result<(), RegisterError> {
    ensure_slot(registry)?;
    registry.register_with_context(
        CommandSpec::new(
            SEND_PANES,
            Layer::Session,
            Stability::Unstable,
            "Lists the panes a send could go to, as a job: it returns the job's handle at \
             once. For zellij the job runs `zellij action list-panes --json --all` and opens \
             the `results` document `results:user.send_panes`, current afterwards: a first \
             line on how to pair (`user.send_pane tool=zellij pane=ID`), then one line per \
             terminal pane of the viewer's own session that has not exited, the viewer's own \
             pane (`ZELLIJ_PANE_ID`) and plugin panes left out, with the id, the command, the \
             directory (relative to the home directory where it is under it) and the title; \
             the lines link nowhere. Panes whose command's program is a known agent (`claude`, \
             `codex`, `gemini`, `aider`, `opencode`) come first, then those whose directory is \
             under the viewer's root, then by id; the paired pane is marked. The result is the \
             document's info and `panes`, each with `id`, `command`, `directory`, `title`, \
             `tab` and `paired`. Everything zellij reports is untrusted text: it is made safe \
             as `doc.text` makes text, and the title, which any program in the pane can set, \
             is cut to 60 characters and never matched on. `tool` defaults to the multiplexer \
             the viewer runs in. Error 1001 `send.no_pane_list` (a tool that cannot list, \
             kitty, wezterm and tmux for now, or no tool and no multiplexer detected; data: \
             `tools`, the tools that can list); 1004 `send.panes_unreadable` (output over 1 \
             MiB, or not the JSON expected); 1004 `user.program_missing` when `zellij` is not \
             on PATH; 1005 `user.timeout` when the list takes over 10 s. A list that exits \
             nonzero ends the job with that call's `exit`, `stdout`, `stderr` and \
             `truncated`.",
        ),
        |ctx: &mut Context<'_, SendTargets>, params: ListParams| list_panes(ctx, params),
    )
}

fn no_pane_list(message: String) -> Error {
    Error::not_found("send.no_pane_list", message).with_data("tools", json!(["zellij"]))
}

fn list_panes(ctx: &mut Context<'_, SendTargets>, params: ListParams) -> Result<Handle, Error> {
    let own = own_pane(ctx.registry_mut());
    match params.tool.as_deref() {
        Some(name) => match Tool::named(name) {
            Some(Tool::Zellij) => {}
            Some(tool) => {
                return Err(no_pane_list(format!(
                    "`{SEND_PANES}`: the panes of {} cannot be listed; the tools that can are \
                     [\"zellij\"]",
                    tool.table()
                )));
            }
            None => return Err(unknown_target(name)),
        },
        None => {
            let in_zellij = ctx
                .registry_mut()
                .state::<SendEnv>()
                .is_some_and(|env| env.get("ZELLIJ").is_some());
            if !in_zellij {
                return Err(no_pane_list(format!(
                    "`{SEND_PANES}`: the viewer does not run in a multiplexer whose panes can be \
                     listed; give `tool`, one of [\"zellij\"]"
                )));
            }
        }
    }
    let registry = ctx.registry_mut();
    let root = registry
        .state::<Open>()
        .map(default_root)
        .unwrap_or_default();
    let home = home_dir();
    let paired = registry
        .state::<SendTargets>()
        .and_then(|slot| slot.pane(Tool::Zellij).map(str::to_owned));
    let inspect = Inspect {
        limit: panes::LIMIT + 1,
        look: Box::new(move |finished| {
            let mut listed = panes::parse_zellij(&finished.stdout.bytes, own.as_deref())
                .map_err(|why| unreadable(SEND_PANES, &why))?;
            panes::order(&mut listed, &root);
            let rows = panes::rows(&listed, paired.as_deref(), home.as_deref());
            let each: Vec<Value> = listed
                .iter()
                .map(|pane| {
                    json!({
                        "id": pane.id,
                        "command": pane.command,
                        "directory": pane.directory,
                        "title": pane.title,
                        "tab": pane.tab,
                        "paired": paired.as_deref() == Some(pane.id.as_str()),
                    })
                })
                .collect();
            Ok(Flow::Done(json!({"panes": each, "rows": rows})))
        }),
    };
    let handle = run_calls_inspecting(
        registry,
        vec![panes::list_call()],
        SEND_PANES,
        Some(inspect),
    )?;
    after(registry, &handle, |registry, result| {
        let Some(rows) = result["rows"].as_array() else {
            return result;
        };
        let entries: Vec<Entry> = rows
            .iter()
            .map(|row| Entry {
                text: row.as_str().unwrap_or_default().to_owned(),
                target: None,
            })
            .collect();
        let document = results_document("results:user.send_panes".to_owned(), &entries);
        let mut shown = match serde_json::to_value(DocInfo::of(&document)) {
            Ok(Value::Object(info)) => info,
            _ => serde_json::Map::new(),
        };
        shown.insert("panes".to_owned(), result["panes"].clone());
        if let Some(open) = registry.state_mut::<Open>() {
            open.jump_derived(document);
        }
        Value::Object(shown)
    });
    Ok(handle)
}

impl SendTargets {
    /// The pane set for `tool`.
    fn pane(&self, tool: Tool) -> Option<&str> {
        self.panes
            .iter()
            .find(|(t, _)| *t == tool)
            .map(|(_, pane)| pane.as_str())
    }
}

fn unknown_target(name: &str) -> Error {
    Error::not_found(
        "send.unknown_target",
        format!("`{name}` is not a tool to send to; there are {TOOLS:?}"),
    )
    .with_data("targets", json!(TOOLS))
}

/// The tools a send goes through, by name, sorted.
const TOOLS: [&str; 4] = ["kitty", "tmux", "wezterm", "zellij"];

/// `pane` as a pane of `tool`, or 1001 `send.invalid_pane`.
fn checked_pane(name: &str, tool: Tool, pane: &str) -> Result<(), Error> {
    check_pane(tool, pane).map_err(|why| {
        Error::not_found(
            "send.invalid_pane",
            format!("`{name}`: the {} pane {why}", tool.table()),
        )
    })
}

/// Reads the targets and templates the configuration holds, at
/// start-up; their problems join the configuration's issues.
pub(crate) fn apply(registry: &mut Registry) {
    let read = read(
        registry
            .state_mut::<ConfigLoad>()
            .expect("the configuration slot is inserted at registration"),
    );
    install(registry, read);
}

/// `config.reload`: replaces the targets and templates with those the
/// files, read again, hold.
pub(super) fn reload(ctx: &mut Context<'_, ConfigLoad>) {
    let read = read(ctx.state_mut());
    install(ctx.registry_mut(), read);
}

/// The targets and templates of every file `config` read, the later
/// layer replacing per tool and per name; their problems are added to
/// its issues.
fn read(config: &mut ConfigLoad) -> (Targets, Templates) {
    let mut targets = Targets::default();
    let mut templates = Templates::shipped();
    for file in &config.files {
        let issues = targets
            .apply(&file.text)
            .into_iter()
            .chain(templates.apply(&file.text));
        config.issues.extend(issues.map(|issue| ConfigIssue {
            file: file.path.clone(),
            line: Some(issue.line),
            message: issue.message,
        }));
    }
    (targets, templates)
}

fn install(registry: &mut Registry, (targets, templates): (Targets, Templates)) {
    if let Some(slot) = registry.state_mut::<SendTargets>() {
        slot.targets = targets;
        slot.templates = templates;
    }
    enumerate(registry);
    refresh_discovery(registry);
}

/// Why `name` has no pane: no `pane` was given and none is set.
fn no_target(name: &str, tool: Tool) -> Error {
    Error::unavailable(
        "send.no_target",
        format!(
            "`{name}`: no pane for {}; set one with `{SEND_PANE} tool={} pane=...` or give \
             `pane` to this send",
            tool.table(),
            tool.table()
        ),
    )
}

/// The body of `text`, or why nothing is to be sent.
fn checked(name: &str, text: &str) -> Result<Body, Error> {
    let body = Body::new(text);
    if body.as_str().is_empty() {
        return Err(Error::nothing_to_do(
            "send.empty",
            format!("`{name}`: there is no text to send"),
        ));
    }
    let bytes = body.as_str().len();
    if bytes > MAX_BYTES {
        return Err(Error::not_permitted(
            "send.too_long",
            format!("`{name}`: the text is {bytes} bytes; at most {MAX_BYTES} are sent"),
        )
        .with_data("bytes", bytes.into())
        .with_data("limit", MAX_BYTES.into()));
    }
    Ok(body)
}

fn send(
    ctx: &mut Context<'_, SendTargets>,
    tool: Tool,
    name: &str,
    text: &str,
    pane: Option<&str>,
) -> Result<Handle, Error> {
    let slot = ctx.state_mut();
    let target = Target {
        target: resolve_pane(slot, tool, name, pane)?,
        submit: slot.targets.submit(tool),
    };
    if !slot.targets.is_usable(tool) {
        return Err(Error::unavailable(
            "send.no_target",
            format!(
                "`{name}`: `to` in `[send.{}]` is not an address",
                tool.table()
            ),
        ));
    }
    let socket = slot.targets.socket(tool).map(str::to_owned);
    let body = checked(name, text)?;
    if tool == Tool::Kitty && socket.is_none() && !listen_on_is_set(ctx.registry_mut()) {
        return Err(Error::unavailable(
            "send.kitty_no_socket",
            format!(
                "`{name}`: kitty is reached over a socket only; write `to` in `[send.kitty]` \
                 or set `KITTY_LISTEN_ON` where pathlamp runs (`kitten` would otherwise talk to \
                 this terminal)"
            ),
        ));
    }
    let mut calls = calls_to(tool, &target, &body, &buffer_name(), socket.as_deref());
    if tool != Tool::Zellij {
        return run_calls(ctx.registry_mut(), calls, name);
    }
    let own = own_pane(ctx.registry_mut());
    let recorded = if pane.is_none() {
        ctx.state_mut().recorded.clone()
    } else {
        None
    };
    calls.insert(0, panes::list_call());
    let name_owned = name.to_owned();
    let pane = target.target;
    let check = Inspect {
        limit: panes::LIMIT + 1,
        look: Box::new(move |finished| {
            let listed = panes::parse_zellij(&finished.stdout.bytes, own.as_deref())
                .map_err(|why| unreadable(&name_owned, &why))?;
            match panes::check(&listed, &pane, recorded.as_deref()) {
                Verdict::Ready => Ok(Flow::Continue),
                Verdict::Gone => Err(pane_gone(&name_owned, &pane)),
                Verdict::Changed { recorded, now } => {
                    Err(pane_changed(&name_owned, &pane, recorded, now))
                }
            }
        }),
    };
    run_calls_inspecting(ctx.registry_mut(), calls, name, Some(check))
}

/// The pane a send to `tool` goes to: `given`, checked, else the one
/// set; else 1004 `send.no_target`.
fn resolve_pane(
    slot: &SendTargets,
    tool: Tool,
    name: &str,
    given: Option<&str>,
) -> Result<String, Error> {
    match given {
        Some(pane) => {
            checked_pane(name, tool, pane)?;
            Ok(pane.to_owned())
        }
        None => slot
            .pane(tool)
            .map(str::to_owned)
            .ok_or_else(|| no_target(name, tool)),
    }
}

/// Whether `KITTY_LISTEN_ON` names a socket, for `kitten` to read.
fn listen_on_is_set(registry: &Registry) -> bool {
    registry
        .state::<SendEnv>()
        .is_some_and(|env| env.get("KITTY_LISTEN_ON").is_some())
}

const SEND: &str = "user.send";

#[derive(Deserialize, JsonSchema)]
struct SendParams {
    /// The tool to send through. Default: the last used in this
    /// session, else the only tool with a pane set.
    target: Option<String>,
    /// The pane this one send goes to; it changes nothing `user.send_pane`
    /// set. Default: the pane set for the target.
    pane: Option<Pane>,
    /// The template to render: a name of `[send.templates.<name>]` or a
    /// shipped one (`refactor`, `explain`, `fix`). Default: the last
    /// used in this session, else `refactor`.
    template: Option<String>,
    /// Returns the text a send would deliver, and sends and remembers
    /// nothing.
    dry: Option<bool>,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    /// The job of the send; absent with `dry`.
    #[serde(skip_serializing_if = "Option::is_none")]
    job: Option<String>,
    /// `running`; absent with `dry`.
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
    target: String,
    template: String,
    /// The lines of the body.
    lines: usize,
    /// The bytes of the body, as it is sent.
    bytes: usize,
    /// The placeholders the template has that are not known, rendered as
    /// they are.
    warnings: Vec<String>,
    /// The body a send delivers; only with `dry`.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

/// Registers `user.send`.
pub(super) fn register_send(registry: &mut Registry) -> Result<(), RegisterError> {
    ensure_slot(registry)?;
    registry.register_with_context(
        CommandSpec::new(
            SEND,
            Layer::Session,
            Stability::Unstable,
            "Sends the selection, put in a template, to a terminal: renders the template \
             with the selection (`sel.get`) and the document's values (`{path}`, `{line}`, \
             `{language}`), and sends it through `user.send_<target>`, whose text is made safe \
             there and only there. `target` and `template` default to the last used in this \
             session; with the pane of one tool set (`user.send_pane`) it is the default \
             target, and the template `refactor` the default one. `pane` is where this one send \
             goes. Returns the job's handle, `target`, `template`, \
             `lines`, `bytes` and `warnings` (placeholders that are not known, left as they \
             are). With `dry=true` it returns the same and the `text` a send would deliver, and \
             starts and remembers nothing. Error 1001 `send.unknown_target`, \
             `send.unknown_template` (data: the names there are) or `send.invalid_pane`; 1002 \
             `sel.none` or `sel.no_document`; 1004 `send.no_target` (no pane set for the target \
             and none given, or no target and the panes of several tools set and none used yet; \
             data: `targets`, the tools that have a pane); 1006 without a client; and the send \
             command's own.",
        ),
        |ctx: &mut Context<'_, SendTargets>, params: SendParams| send_selection(ctx, params),
    )?;
    enumerate(registry);
    Ok(())
}

/// Puts the four tools and the template names into the schema
/// `user.send` is described by, so that completion offers them. Not for
/// a declared `user.send`, which is another command.
fn enumerate(registry: &mut Registry) {
    if is_declared(registry, SEND) {
        return;
    }
    let Some(slot) = registry.state::<SendTargets>() else {
        return;
    };
    let templates: Vec<&str> = slot.templates.names();
    let mut schema = schema_for!(SendParams).to_value();
    for (key, names) in [("target", TOOLS.to_vec()), ("template", templates)] {
        if let Some(property) = schema["properties"].get_mut(key) {
            let description = property["description"].clone();
            *property = json!({
                "description": description,
                "anyOf": [{"type": "string", "enum": names}, {"type": "null"}],
            });
        }
    }
    registry.set_params_schema(SEND, schema);
}

/// The names of the tools with a pane set, sorted.
fn with_pane(slot: &SendTargets) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = slot.panes.iter().map(|(tool, _)| tool.table()).collect();
    names.sort_unstable();
    names
}

fn send_selection(ctx: &mut Context<'_, SendTargets>, params: SendParams) -> Result<Sent, Error> {
    let pane = params.pane.as_ref().map(Pane::to_text);
    let (tool, template) = {
        let slot = ctx.state_mut();
        let tool = choose_target(slot, &params)?;
        let name = format!("user.send_{}", tool.table());
        resolve_pane(slot, tool, &name, pane.as_deref())?;
        (tool, choose_template(slot, &params)?)
    };
    let selected = ctx.dispatch("sel.get", json!({}))?;
    let selection = selected["text"].as_str().unwrap_or_default().to_owned();
    let line = selected["range"]["start"]["line"]
        .as_u64()
        .and_then(|line| usize::try_from(line).ok())
        .unwrap_or(1);
    let (path, language) = document_values(ctx.registry_mut());
    let text = ctx
        .state_mut()
        .templates
        .get(&template)
        .expect("choose_template found the template")
        .to_owned();
    let rendered = render(
        &text,
        &Fill {
            selection,
            path,
            line,
            language,
        },
    );
    let name = format!("user.send_{}", tool.table());
    let dry = params.dry.unwrap_or(false);
    let body = if dry {
        checked(&name, &rendered.text)?
    } else {
        Body::new(&rendered.text)
    };
    let mut sent = Sent {
        job: None,
        state: None,
        target: tool.table().to_owned(),
        template: template.clone(),
        lines: body.as_str().lines().count(),
        bytes: body.as_str().len(),
        warnings: rendered.unknown,
        text: None,
    };
    if dry {
        sent.text = Some(body.as_str().to_owned());
        return Ok(sent);
    }
    let mut call = json!({"text": rendered.text});
    if let Some(pane) = &pane {
        call["pane"] = json!(pane);
    }
    let handle = ctx.dispatch(&name, call)?;
    sent.job = handle["job"].as_str().map(str::to_owned);
    sent.state = handle["state"].as_str().map(str::to_owned);
    let slot = ctx.state_mut();
    slot.last_target = Some(tool);
    slot.last_template = Some(template);
    Ok(sent)
}

/// The tool to send through: the one named, else the last used, else
/// the only one with a pane set.
fn choose_target(slot: &SendTargets, params: &SendParams) -> Result<Tool, Error> {
    if let Some(wanted) = &params.target {
        return Tool::named(wanted).ok_or_else(|| unknown_target(wanted));
    }
    if let Some(tool) = slot.last_target {
        return Ok(tool);
    }
    match &slot.panes[..] {
        [(only, _)] => Ok(*only),
        _ => Err(Error::unavailable(
            "send.no_target",
            if slot.panes.is_empty() {
                format!("no pane is set; set one with `{SEND_PANE} tool=... pane=...`")
            } else {
                format!(
                    "`user.send` needs a `target`: panes are set for {:?}",
                    with_pane(slot)
                )
            },
        )
        .with_data("targets", json!(with_pane(slot)))),
    }
}

/// The template to render: the one named, else the last used, else
/// `refactor`.
fn choose_template(slot: &SendTargets, params: &SendParams) -> Result<String, Error> {
    if let Some(wanted) = &params.template {
        return match slot.templates.get(wanted) {
            Some(_) => Ok(wanted.clone()),
            None => Err(Error::not_found(
                "send.unknown_template",
                format!(
                    "`{wanted}` is not a template; there are {:?}",
                    slot.templates.names()
                ),
            )
            .with_data("templates", json!(slot.templates.names()))),
        };
    }
    Ok(slot
        .last_template
        .clone()
        .filter(|name| slot.templates.get(name).is_some())
        .unwrap_or_else(|| "refactor".to_owned()))
}

/// The path (relative to the project root when the file is under it;
/// empty for a document that is not a file) and the language of the
/// current document.
fn document_values(registry: &mut Registry) -> (String, Option<String>) {
    let Some(open) = registry.state::<Open>() else {
        return (String::new(), None);
    };
    let Some(document) = open.current() else {
        return (String::new(), None);
    };
    let language = document.language.clone();
    if !has_file(&document.path, document.kind) {
        return (String::new(), language);
    }
    let root = default_root(open);
    let file = Path::new(&document.path);
    let relative = file
        .strip_prefix(&root)
        .ok()
        .map(Path::to_path_buf)
        .or_else(|| {
            std::fs::canonicalize(file)
                .ok()?
                .strip_prefix(&root)
                .ok()
                .map(Path::to_path_buf)
        });
    let path = relative.as_deref().unwrap_or(file);
    (path.to_string_lossy().into_owned(), language)
}
