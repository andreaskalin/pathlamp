//! `view.send`, the command behind the send key: the selection goes to
//! the pane that is paired, or the list of panes opens to pick one.
//!
//! The core renders the template and starts the send
//! ([`pathlamp_core::send_to_paired`]), whose own job checks the pane before
//! it pastes. With no pane paired the command is `prompt.open kind=panes`.
//! The text of a send under way is kept here until its job has ended
//! ([`refresh`]): when the pane was refused, that list opens with the same
//! text, no row selected, and the reason on the status line. If another
//! prompt or a question is open by then, only the reason is told.
//!
//! A call that only repeats the one before is dropped ([`crate::repeats`]):
//! it answers nothing and leaves the message on the status line, which any
//! other call that did something has cleared.

use std::sync::mpsc::Receiver;

use pathlamp_core::command::{
    CommandSpec, Context, Error, Event as Published, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::help::sheet::keys_of;
use pathlamp_core::{PairedSend, PaneSend, Session, send_to_paired};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::repeats::Repeats;
use crate::view::{ViewState, view_state};

#[derive(Deserialize, JsonSchema)]
struct SendParams {
    /// The template to render, as `user.send` takes it. Default: the last
    /// used in this session, else `refactor`.
    template: Option<String>,
}

/// What `view.send` answers: nothing when it opened the list of panes or
/// was dropped.
#[derive(Default, Serialize, JsonSchema)]
struct Sent {
    /// The job of the send.
    #[serde(skip_serializing_if = "Option::is_none")]
    job: Option<String>,
    /// The tool it goes through; absent when a declaration replaces
    /// `user.send`.
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<&'static str>,
}

/// The send that `view.send` started last, but for a declared `user.send`:
/// that one may run for long, and has no list to open.
struct Sending {
    finished: Receiver<Published>,
    under_way: Option<UnderWay>,
}

struct UnderWay {
    job: String,
    /// The text, for the list.
    send: PaneSend,
}

/// Registers `view.send`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    let finished = registry.bus().subscribe_in_process("user.finished");
    registry.insert_state(Sending {
        finished,
        under_way: None,
    })?;
    registry.register_with_context(
        CommandSpec::new(
            "view.send",
            Layer::View,
            Stability::Unstable,
            "Sends the selection, put in a template, as `user.send` does, to the pane that \
             is paired: with several and none used yet, that of the multiplexer the viewer \
             runs in. Returns the job's handle, `job` and `target`. With no pane paired it \
             opens the list of panes (`prompt.open kind=panes` with the same `template`) and \
             returns nothing. When the send is refused because the pane is gone or runs \
             another command than when it was paired (`send.pane_gone`, \
             `send.pane_changed`), nothing was pasted, and that list opens with the reason on \
             the status line, no row selected, and the text rendered at the call; with \
             another prompt open only the reason is told. A call less than a second after \
             one that sent or opened the list, or after another dropped one, is dropped, as \
             is one while its send is under way (a declared `user.send` apart), so that a \
             key held down sends once: it returns nothing and leaves the message on the status line. A `[commands.send]` \
             declaration is run in place of `user.send`, and the list never opens then. \
             Error 1002 `sel.none` or `sel.no_document`, whatever else is wrong; 1001 `send.no_pane_list` with no \
             pane paired and no list to be had; 1006 without a client; else the errors of \
             `user.send`.",
        ),
        send,
    )
}

fn repeats<'a>(ctx: &'a mut Context<'_, ViewState>) -> Result<&'a mut Repeats, Error> {
    ctx.other_state()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the repeats slot is missing"))
}

fn sending<'a>(ctx: &'a mut Context<'_, ViewState>) -> Result<&'a mut Sending, Error> {
    ctx.other_state()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the sending slot is missing"))
}

fn send(ctx: &mut Context<'_, ViewState>, params: SendParams) -> Result<Sent, Error> {
    ctx.state_mut().client_size()?;
    let under_way = sending(ctx)?.under_way.is_some();
    let repeats_of = repeats(ctx)?;
    repeats_of.claim();
    if repeats_of.drops_call(under_way) {
        return Ok(Sent::default());
    }
    let template = params.template.as_deref();
    let started = send_to_paired(ctx, template).map_err(|error| how_to_select(ctx, error))?;
    ctx.state_mut().go_back();
    let job_of = |handle: &Value| handle["job"].as_str().map(str::to_owned);
    let sent = match started {
        PairedSend::NotPaired => {
            open_list(ctx, template)?;
            return Ok(Sent::default());
        }
        PairedSend::Declared(handle) => Sent {
            job: job_of(&handle),
            target: None,
        },
        PairedSend::Started { handle, tool, send } => {
            let job = job_of(&handle);
            sending(ctx)?.under_way = job.clone().map(|job| UnderWay { job, send });
            Sent {
                job,
                target: Some(tool),
            }
        }
    };
    ctx.state_mut().set_message(None);
    repeats(ctx)?.called();
    Ok(sent)
}

/// Opens the list of panes, where the key that ran the command would be
/// typed if it is held down.
fn open_list(ctx: &mut Context<'_, ViewState>, template: Option<&str>) -> Result<(), Error> {
    let params = json!({ "kind": "panes", "template": template });
    ctx.dispatch("prompt.open", params)?;
    ctx.state_mut().set_message(None);
    let repeats = repeats(ctx)?;
    repeats.called();
    repeats.drop_held();
    Ok(())
}

/// `error`, or when it says that nothing is selected, one that names the
/// keys that select lines, as the keymap in effect has them.
fn how_to_select(ctx: &mut Context<'_, ViewState>, error: Error) -> Error {
    if error.kind() != "sel.none" {
        return error;
    }
    let mut key = |context: &str, command: &str| {
        let bound = crate::wrap::bound(ctx, context);
        keys_of(context, &bound, command).into_iter().next()
    };
    const LINES: &str = "sel.start mode=line";
    let keys = key("document", LINES).map(|key| format!("`{key}`"));
    let keys = keys.or_else(|| {
        let mode = key("document", "view.column enabled=true")?;
        let lines = key("cursor", LINES)?;
        Some(format!("`{mode}`, then `{lines}`"))
    });
    match keys {
        Some(keys) => Error::nothing_to_do(
            "sel.none",
            format!("nothing is selected: select lines with {keys}"),
        ),
        None => error,
    }
}

/// Goes on with the send under way when its job has ended.
pub(crate) fn refresh(session: &mut Session) {
    let Some(sending) = session.state_mut::<Sending>() else {
        return;
    };
    let ended: Vec<Published> = sending.finished.try_iter().collect();
    let Some(under_way) = &sending.under_way else {
        return;
    };
    let Some(event) = ended.iter().find(|e| e.data["job"] == under_way.job) else {
        return;
    };
    if let Some(sent) = sending.under_way.take() {
        refused(session, sent.send, &event.data["error"]);
    }
}

/// Opens the list for the text of `send` when `error`, what its job ended
/// with, says that the pane was refused, and tells why it was.
fn refused(session: &mut Session, send: PaneSend, error: &Value) {
    let Some(mut reason) = send.refusal(error) else {
        return;
    };
    if !crate::prompt::is_open(session) && view_state(session).question.is_none() {
        match crate::prompt::pick_again(session, send) {
            Ok(()) => crate::repeats::drop_held(session),
            Err(error) => reason = error.message().to_owned(),
        }
    }
    view_state(session).set_message(Some(reason));
}
