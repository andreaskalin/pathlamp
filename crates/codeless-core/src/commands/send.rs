//! `user.send_zellij` and `user.send_tmux`: a text sent as a bracketed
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
//! Shipped in the `user` namespace (`user::SHIPPED`): a declaration
//! `[commands.send_zellij]` replaces one.

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_ext::send::{Body, MAX_BYTES, Targets, Tool, buffer_name, calls};
use schemars::JsonSchema;
use serde::Deserialize;

use super::user::run_calls;
use crate::config_files::{ConfigIssue, ConfigLoad};
use crate::jobs::Handle;

/// The targets in effect.
#[derive(Default)]
pub(crate) struct SendTargets(Targets);

#[derive(Deserialize, JsonSchema)]
struct Params {
    /// The text to send, as a bracketed paste. Made safe first: no
    /// escape sequence and no control character but tab and line feed
    /// reaches the pane.
    text: String,
}

/// Registers `user.send_<tool>`, and the targets' slot the first time.
/// Called again when a declaration of the same name is removed.
fn register_tool(
    registry: &mut Registry,
    tool: Tool,
    name: &'static str,
    description: &'static str,
) -> Result<(), RegisterError> {
    if registry.state::<SendTargets>().is_none() {
        registry.insert_state(SendTargets::default())?;
    }
    registry.register_with_context(
        CommandSpec::new(name, Layer::Session, Stability::Unstable, description),
        move |ctx: &mut Context<'_, SendTargets>, params: Params| {
            send(ctx, tool, name, &params.text)
        },
    )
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

/// Reads the targets the configuration holds, at start-up; their
/// problems join the configuration's issues.
pub(crate) fn apply(registry: &mut Registry) {
    let targets = read(
        registry
            .state_mut::<ConfigLoad>()
            .expect("the configuration slot is inserted at registration"),
    );
    install(registry, targets);
}

/// `config.reload`: replaces the targets with those the files, read
/// again, hold.
pub(super) fn reload(ctx: &mut Context<'_, ConfigLoad>) {
    let targets = read(ctx.state_mut());
    install(ctx.registry_mut(), targets);
}

/// The targets of every file `config` read, the later layer replacing
/// per tool; their problems are added to its issues.
fn read(config: &mut ConfigLoad) -> Targets {
    let mut targets = Targets::default();
    for file in &config.files {
        let issues = targets.apply(&file.text);
        config
            .issues
            .extend(issues.into_iter().map(|issue| ConfigIssue {
                file: file.path.clone(),
                line: Some(issue.line),
                message: issue.message,
            }));
    }
    targets
}

fn install(registry: &mut Registry, targets: Targets) {
    if let Some(slot) = registry.state_mut::<SendTargets>() {
        slot.0 = targets;
    }
}

fn send(
    ctx: &mut Context<'_, SendTargets>,
    tool: Tool,
    name: &str,
    text: &str,
) -> Result<Handle, Error> {
    let target = ctx.state_mut().0.get(tool).cloned().ok_or_else(|| {
        Error::unavailable(
            "send.no_target",
            format!(
                "`{name}`: no target; name one in the user file, as `[send.{}]` with `{}`",
                tool.table(),
                tool.pane_key()
            ),
        )
    })?;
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
    run_calls(
        ctx.registry_mut(),
        calls(tool, &target, &body, &buffer_name()),
        name,
    )
}
