//! `user.send_zellij`, `user.send_tmux`, `user.send_kitty` and
//! `user.send_wezterm`: a text sent as a bracketed
//! paste to the pane `[send.<tool>]` names, through the tool's own
//! remote-control program. The targets are read by `codeless-ext` from
//! every configuration file, the later layer replacing per tool, and
//! again on `config.reload`; a layer from the project being read does
//! not exist, so a target is only ever the reader's own.
//!
//! What is sent is a [`Body`], made safe whoever gave the text, and it
//! is never split: one argument after `--`, or one call's input. The
//! calls run as a job ([`run_calls`]); a refusal that needs no program
//! (no target, no text, a text too long) starts nothing.
//!
//! `user.send` chooses: it reads the selection (`sel.get`), renders the
//! template with it and the document's values, and sends the result
//! through `user.send_<target>`, whose [`Body`] alone makes it safe. The
//! target and the template default to the last used in the session. Its
//! parameter schema enumerates the configured targets and the template
//! names, so that `prompt.complete` offers them.
//!
//! Shipped in the `user` namespace (`user::SHIPPED`): a declaration
//! `[commands.send_zellij]` replaces one.

use std::path::Path;

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_ext::send::{Body, MAX_BYTES, Targets, Tool, buffer_name, calls_to};
use codeless_ext::templates::{Fill, Templates, render};
use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::editor::Lookup;
use super::fs::default_root;
use super::open::Open;
use super::refresh_discovery;
use super::user::{is_declared, run_calls};
use crate::config_files::{ConfigIssue, ConfigLoad};
use crate::jobs::Handle;
use crate::watch::has_file;

/// What the sending commands work on: the targets and the templates in
/// effect, and the target and template the last send of this session
/// used (never written to disk).
struct SendTargets {
    targets: Targets,
    templates: Templates,
    last_target: Option<Tool>,
    last_template: Option<String>,
}

impl Default for SendTargets {
    fn default() -> Self {
        SendTargets {
            targets: Targets::default(),
            templates: Templates::shipped(),
            last_target: None,
            last_template: None,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct Params {
    /// The text to send, as a bracketed paste. Made safe first: no
    /// escape sequence and no control character but tab and line feed
    /// reaches the pane.
    text: String,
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
            send(ctx, tool, name, &params.text)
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
        "Sends `text` to the zellij pane `[send.zellij] pane_id` names (`terminal_N`, \
         `plugin_N` or `N`), as a bracketed paste: `zellij action paste`, the text one argument. \
         The text is made safe first: no escape sequence and no control character but tab and \
         line feed reaches the pane. With `submit = true` a carriage return follows as a call of \
         its own. A pane whose program has not turned bracketed paste on runs each line. Returns \
         a job handle; the job's result is `exit`, `stdout`, `stderr` and `truncated` of the \
         call that ended the send, and a nonzero exit is not an error. Error 1002 `send.empty`; \
         1003 `send.too_long` (data: `bytes`, `limit`); 1004 `send.no_target` without a \
         `[send.zellij]` table with a usable `pane_id`, 1004 `user.program_missing` when \
         `zellij` is not on PATH; 1005 `user.timeout` when the send takes over 10 s.",
    )
}

/// Registers `user.send_tmux`.
pub(super) fn register_tmux(registry: &mut Registry) -> Result<(), RegisterError> {
    register_tool(
        registry,
        Tool::Tmux,
        "user.send_tmux",
        "Sends `text` to the tmux pane `[send.tmux] pane` names, as a bracketed paste: \
         `tmux load-buffer` of a buffer of its own, the text on its input, then \
         `tmux paste-buffer -p -d`, which deletes the buffer; when the paste fails the buffer is \
         deleted by a call of its own. The text is made safe first: no escape sequence and no \
         control character but tab and line feed reaches the pane. With `submit = true` an Enter \
         follows as a call of its own. A pane whose program has not turned bracketed paste on \
         runs each line. Returns a job handle; the job's result is `exit`, `stdout`, `stderr` \
         and `truncated` of the call that ended the send, and a nonzero exit is not an error. \
         Error 1002 `send.empty`; 1003 `send.too_long` (data: `bytes`, `limit`); 1004 \
         `send.no_target` without a `[send.tmux]` table with a usable `pane`, 1004 \
         `user.program_missing` when `tmux` is not on PATH; 1005 `user.timeout` when the send \
         takes over 10 s.",
    )
}

/// Registers `user.send_kitty`.
pub(super) fn register_kitty(registry: &mut Registry) -> Result<(), RegisterError> {
    register_tool(
        registry,
        Tool::Kitty,
        "user.send_kitty",
        "Sends `text` to the kitty windows `[send.kitty] match` names (`id:N`; a pattern may match \
         more than one window), as a bracketed paste: `kitten @ [--to ADDR] send-text --match \
         MATCH --bracketed-paste enable --stdin`, the text on its input. kitty is reached over a \
         socket only: ADDR is `[send.kitty] to`, or, when that is not written, `kitten` reads \
         `KITTY_LISTEN_ON` itself and no `--to` is passed. The text is made safe first: no \
         escape sequence and no control character but tab and line feed reaches the window. With \
         `submit = true` a carriage return follows as a call of its own. Returns a job handle; \
         the job's result is `exit`, `stdout`, `stderr` and `truncated` of the call that ended \
         the send, and a nonzero exit is not an error. Error 1002 `send.empty`; 1003 \
         `send.too_long` (data: `bytes`, `limit`); 1004 `send.no_target` without a `[send.kitty]` \
         table with a usable `match`, 1004 `send.kitty_no_socket` with neither `to` nor \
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
        "Sends `text` to the wezterm pane `[send.wezterm] pane_id` names (a number), as a paste: \
         `wezterm cli send-text --pane-id N`, the text on its input. The text is made safe \
         first: no escape sequence and no control character but tab and line feed reaches the \
         pane. With `submit = true` a carriage return follows as `wezterm cli send-text \
         --no-paste --pane-id N`, a call of its own. Returns a job handle; the job's result is \
         `exit`, `stdout`, `stderr` and `truncated` of the call that ended the send, and a \
         nonzero exit is not an error. Error 1002 `send.empty`; 1003 `send.too_long` (data: \
         `bytes`, `limit`); 1004 `send.no_target` without a `[send.wezterm]` table with a usable \
         `pane_id`, 1004 `user.program_missing` when `wezterm` is not on PATH; 1005 \
         `user.timeout` when the send takes over 10 s.",
    )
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

/// Why `name` has no target: the first send to a tool with no table.
fn no_target(name: &str, tool: Tool) -> Error {
    Error::unavailable(
        "send.no_target",
        format!(
            "`{name}`: no target; name one in the user file, as `[send.{}]` with `{}`",
            tool.table(),
            tool.pane_key()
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
) -> Result<Handle, Error> {
    let target = ctx
        .state_mut()
        .targets
        .get(tool)
        .cloned()
        .ok_or_else(|| no_target(name, tool))?;
    let body = checked(name, text)?;
    let socket = ctx.state_mut().targets.socket(tool).map(str::to_owned);
    if tool == Tool::Kitty && socket.is_none() && !listen_on_is_set(ctx.registry_mut()) {
        return Err(Error::unavailable(
            "send.kitty_no_socket",
            format!(
                "`{name}`: kitty is reached over a socket only; write `to` in `[send.kitty]` \
                 or set `KITTY_LISTEN_ON` where codeless runs (`kitten` would otherwise talk to \
                 this terminal)"
            ),
        ));
    }
    run_calls(
        ctx.registry_mut(),
        calls_to(tool, &target, &body, &buffer_name(), socket.as_deref()),
        name,
    )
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
    /// The tool to send through: a configured `[send.<tool>]`. Default:
    /// the last used in this session, else the only one configured.
    target: Option<String>,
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
             session; with one target configured it is the default target, and the template \
             `refactor` the default one. Returns the job's handle, `target`, `template`, \
             `lines`, `bytes` and `warnings` (placeholders that are not known, left as they \
             are). With `dry=true` it returns the same and the `text` a send would deliver, and \
             starts and remembers nothing. Error 1001 `send.unknown_target` or \
             `send.unknown_template` (data: the names there are); 1002 `sel.none` or \
             `sel.no_document`; 1004 `send.no_target` (none configured, or several and none \
             used yet; data: `targets`); 1006 without a client; and the send command's own.",
        ),
        |ctx: &mut Context<'_, SendTargets>, params: SendParams| send_selection(ctx, params),
    )?;
    enumerate(registry);
    Ok(())
}

/// Puts the configured targets and the template names into the schema
/// `user.send` is described by, so that completion offers them. Not for
/// a declared `user.send`, which is another command.
fn enumerate(registry: &mut Registry) {
    if is_declared(registry, SEND) {
        return;
    }
    let Some(slot) = registry.state::<SendTargets>() else {
        return;
    };
    let mut targets = configured(slot);
    targets.sort_unstable();
    let templates: Vec<&str> = slot.templates.names();
    let mut schema = schema_for!(SendParams).to_value();
    for (key, names) in [("target", targets), ("template", templates)] {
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

/// The names of the tools with a usable `[send.<tool>]`.
fn configured(slot: &SendTargets) -> Vec<&'static str> {
    Tool::ALL
        .into_iter()
        .filter(|tool| slot.targets.get(*tool).is_some())
        .map(Tool::table)
        .collect()
}

fn send_selection(ctx: &mut Context<'_, SendTargets>, params: SendParams) -> Result<Sent, Error> {
    let (tool, template) = {
        let slot = ctx.state_mut();
        (
            choose_target(slot, &params)?,
            choose_template(slot, &params)?,
        )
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
    let handle = ctx.dispatch(&name, json!({"text": rendered.text}))?;
    sent.job = handle["job"].as_str().map(str::to_owned);
    sent.state = handle["state"].as_str().map(str::to_owned);
    let slot = ctx.state_mut();
    slot.last_target = Some(tool);
    slot.last_template = Some(template);
    Ok(sent)
}

/// The tool to send through: the one named, else the last used, else
/// the only one configured.
fn choose_target(slot: &SendTargets, params: &SendParams) -> Result<Tool, Error> {
    let mut names = configured(slot);
    names.sort_unstable();
    let listing = |error: Error| error.with_data("targets", json!(names));
    if let Some(wanted) = &params.target {
        return Tool::named(wanted)
            .filter(|tool| slot.targets.get(*tool).is_some())
            .ok_or_else(|| {
                listing(Error::not_found(
                    "send.unknown_target",
                    format!("`{wanted}` is not a configured target; there are {names:?}"),
                ))
            });
    }
    if let Some(tool) = slot
        .last_target
        .filter(|tool| slot.targets.get(*tool).is_some())
    {
        return Ok(tool);
    }
    match Tool::ALL
        .into_iter()
        .filter(|tool| slot.targets.get(*tool).is_some())
        .collect::<Vec<_>>()[..]
    {
        [only] => Ok(only),
        _ => Err(listing(Error::unavailable(
            "send.no_target",
            if names.is_empty() {
                "no target is configured; name one in the user file, as `[send.<tool>]`".to_owned()
            } else {
                format!("`user.send` needs a `target`: {names:?}")
            },
        ))),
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
