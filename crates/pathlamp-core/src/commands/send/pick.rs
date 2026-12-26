//! A send whose pane is picked from a list, for a client's prompt
//! (`prompt.open kind=panes`). [`PaneSend::prepare`] makes the text of
//! the send from the selection, once; [`PaneSend::list`] starts the job
//! that lists the panes, whose result [`listed_panes`] reads, and
//! [`PaneSend::send_to`] the one that sends to a row of it: it lists the
//! panes again, checks that the row's pane is there and runs the command
//! the row showed, pairs with it, and pastes. Until the check has passed
//! the send can be taken back ([`PaneJob::withdraw`]).
//!
//! The text is kept in the value and nowhere else.

use super::*;

/// The text of a send whose pane is not picked yet.
#[derive(Clone)]
pub struct PaneSend {
    tool: Tool,
    template: String,
    body: Body,
}

/// A pane of the list, every string made safe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneRow {
    /// `terminal_N` or `%N`.
    pub id: String,
    pub command: String,
    /// The working directory, as it is shown: relative to the home
    /// directory where it is under it.
    pub directory: String,
    /// A label any program in the pane can set: for the eye only.
    pub title: String,
    /// Whether it is the pane the sends go to now.
    pub paired: bool,
}

/// How far a job has come that can be taken back.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Checking,
    Withdrawn,
    /// The pane was checked: it is paired, and the paste follows.
    Sending,
}

/// A job of a [`PaneSend`].
pub struct PaneJob {
    id: String,
    stage: Arc<Mutex<Stage>>,
}

impl PaneJob {
    fn new(handle: Handle, stage: Arc<Mutex<Stage>>) -> PaneJob {
        PaneJob {
            id: handle.job,
            stage,
        }
    }

    /// The job's id, as its handle gives it.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Takes the job back: from now on it pairs with nothing and pastes
    /// nothing. False when it is too late, the pane being checked and
    /// the text on its way. A job taken back runs on until its list is
    /// read, unless `job.cancel` ends it.
    pub fn withdraw(&self) -> bool {
        let mut stage = lock(&self.stage);
        if *stage == Stage::Sending {
            return false;
        }
        *stage = Stage::Withdrawn;
        true
    }
}

impl PaneSend {
    /// Renders `template`, by default the one `user.send` would use,
    /// with the selection, for a pane of the multiplexer the viewer runs
    /// in. Error as `user.send` for the template, the selection and the
    /// text; 1001 `send.no_pane_list` outside a multiplexer or in two.
    pub fn prepare<S: 'static>(
        ctx: &mut Context<'_, S>,
        template: Option<&str>,
    ) -> Result<PaneSend, Error> {
        let registry = ctx.registry_mut();
        let slot = registry
            .state::<SendTargets>()
            .ok_or_else(|| Error::internal("rpc.missing_state", "the send slot is missing"))?;
        let template = choose_template(slot, template)?;
        let tool = multiplexer(registry).map_err(|place| {
            no_pane_list(format!(
                "{}: pair with `{SEND_PANE} tool=TOOL pane=PANE`",
                match place {
                    NoList::Neither => "not in zellij or tmux",
                    NoList::Both => "in both zellij and tmux",
                }
            ))
        })?;
        let rendered = render_selection(ctx, &template)?;
        let body = checked(&send_command(tool), &rendered.text)?;
        Ok(PaneSend {
            tool,
            template,
            body,
        })
    }

    /// Starts the job that lists the panes, `user.send_panes` in all but
    /// that it opens no document.
    pub fn list(&self, registry: &mut Registry) -> Result<PaneJob, Error> {
        let handle = start_list(registry, self.tool)?;
        Ok(PaneJob::new(handle, Arc::new(Mutex::new(Stage::Checking))))
    }

    /// Starts the job, `user.send_<tool>`, that pairs with the pane of
    /// `row` and pastes the text there. It ends with 1004
    /// `send.pane_gone` or `send.pane_changed`, nothing paired and
    /// nothing pasted, when the pane is not what the row showed. A
    /// delivery sets the target and the template `user.send` takes next.
    pub fn send_to(&self, registry: &mut Registry, row: &PaneRow) -> Result<PaneJob, Error> {
        let tool = self.tool;
        let slot = registry
            .state::<SendTargets>()
            .ok_or_else(|| Error::internal("rpc.missing_state", "the send slot is missing"))?;
        let target = Target {
            target: row.id.clone(),
            submit: slot.targets.submit(tool),
        };
        let pairs = slot.pairs.clone();
        let own = own_pane(registry, tool);
        let listing = Listing::new(tool);
        let mut calls = calls_to(tool, &target, &self.body, &buffer_name(), None);
        calls.insert(0, listing.call());

        let name = send_command(tool);
        let stage = Arc::new(Mutex::new(Stage::Checking));
        let place = Place::default();
        let ticket = lock(&pairs).start();
        let inspect = Inspect {
            limit: panes::LIMIT + 1,
            look: Box::new({
                let (name, row) = (name.clone(), row.clone());
                let (stage, place) = (stage.clone(), place.clone());
                move |finished| {
                    let listed = listing
                        .parse(&finished.stdout.bytes, own.as_deref())
                        .map_err(|why| unreadable(&name, tool, &why))?;
                    let found = as_shown(&listed, &row, tool)?;
                    let mut stage = lock(&stage);
                    if *stage == Stage::Withdrawn {
                        return Err(Error::cancelled(
                            "job.cancelled",
                            format!("`{name}` was cancelled"),
                        ));
                    }
                    *stage = Stage::Sending;
                    let pair = Pair {
                        ticket,
                        tool,
                        pane: found.id.clone(),
                        command: Some(found.command.clone()),
                    };
                    lock(&pairs).finish(pair);
                    note(&place, named(found));
                    Ok(Flow::Continue)
                }
            }),
        };
        let handle = run_calls_chained(registry, calls, &name, vec![inspect])?;
        let template = self.template.clone();
        after(registry, &handle, move |registry, result| {
            if result["exit"] == 0 {
                remember(registry, tool, &template);
            }
            sent_to(result, &place)
        });
        Ok(PaneJob::new(handle, stage))
    }

    /// Why the pane this went to was refused, when `error`, what its job
    /// ended with, says that it was gone or ran something else than when
    /// it was paired. Nothing was pasted then.
    pub fn refusal(&self, error: &Value) -> Option<String> {
        let data = &error["data"];
        let text = |key: &str| data[key].as_str().unwrap_or_default();
        let pane = shown(text("pane"));
        match data["kind"].as_str()? {
            "send.pane_gone" => Some(gone(&pane, self.tool)),
            "send.pane_changed" => Some(changed(
                &pane,
                "when it was paired",
                text("recorded"),
                text("now"),
            )),
            _ => None,
        }
    }
}

/// What [`send_to_paired`] came to.
pub enum PairedSend {
    /// No pane is paired, and nothing was done.
    NotPaired,
    /// A declaration replaces `user.send`, and was run: its handle.
    Declared(Value),
    /// The send was started: its handle, and the text, for another pane
    /// should this one be refused ([`PaneSend::refusal`]).
    Started {
        handle: Value,
        tool: &'static str,
        send: PaneSend,
    },
}

/// `user.send` for a client that has a list to offer when no pane is
/// paired: renders `template` with the selection, once, and sends it to
/// the pane that is paired. Error as `user.send`, but with nothing selected
/// that is the one, whatever else is wrong.
pub fn send_to_paired<S: 'static>(
    ctx: &mut Context<'_, S>,
    template: Option<&str>,
) -> Result<PairedSend, Error> {
    if is_declared(ctx.registry_mut(), SEND) {
        let mut params = json!({});
        if let Some(template) = template {
            params["template"] = template.into();
        }
        return ctx.dispatch(SEND, params).map(PairedSend::Declared);
    }
    let fill = fill_with_selection(ctx)?;
    let registry = ctx.registry_mut();
    let own = multiplexer(registry).ok();
    let slot = registry
        .state::<SendTargets>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the send slot is missing"))?;
    let Some(tool) = paired_tool(slot, own)? else {
        return Ok(PairedSend::NotPaired);
    };
    let template = choose_template(slot, template)?;
    let rendered = render_with(registry, &template, &fill);
    let handle = deliver(ctx, tool, &template, &rendered.text, None)?;
    Ok(PairedSend::Started {
        handle,
        tool: tool.table(),
        send: PaneSend {
            tool,
            template,
            body: Body::new(&rendered.text),
        },
    })
}

/// The tool whose pane is the paired one: the last used, else the only
/// one with a pane, else `own`, the multiplexer the viewer runs in. `None`
/// when no tool has a pane; the error of `user.send` when several have and
/// none of these is among them.
fn paired_tool(slot: &SendTargets, own: Option<Tool>) -> Result<Option<Tool>, Error> {
    let paired = with_pane(slot);
    let has_pane = |tool: &Tool| paired.contains(&tool.table());
    if let Some(last) = slot.last_target.filter(has_pane) {
        return Ok(Some(last));
    }
    match paired[..] {
        [] => Ok(None),
        [only] => Ok(Tool::named(only)),
        _ => match own.filter(has_pane) {
            Some(own) => Ok(Some(own)),
            None => Err(no_one_target(&paired)),
        },
    }
}

/// What is said of a pane that is not there any more. This and
/// [`changed`] begin with the pane, for the line they are read on.
fn gone(id: &str, tool: Tool) -> String {
    format!(
        "{id} is no pane of this `{}` session any more",
        tool.table()
    )
}

/// What is said of a pane that ran `before` then, `when`, and now `now`.
fn changed(id: &str, when: &str, before: &str, now: &str) -> String {
    format!(
        "{id} ran `{}` {when} and now runs `{}`",
        shown(before),
        shown(now)
    )
}

/// The pane of `row` among `listed`, when it runs what the row showed.
fn as_shown<'a>(
    listed: &'a [panes::Pane],
    row: &PaneRow,
    tool: Tool,
) -> Result<&'a panes::Pane, Error> {
    let id = &row.id;
    let Some(found) = panes::find(listed, id) else {
        return Err(Error::unavailable("send.pane_gone", gone(id, tool))
            .with_data("pane", id.as_str().into()));
    };
    if found.command != row.command {
        return Err(Error::unavailable(
            "send.pane_changed",
            changed(id, "in the list", &row.command, &found.command),
        )
        .with_data("pane", id.as_str().into())
        .with_data("recorded", row.command.as_str().into())
        .with_data("now", found.command.as_str().into()));
    }
    Ok(found)
}

/// The rows of a list, from the result of the job of [`PaneSend::list`];
/// `None` when the list call failed.
pub fn listed_panes(result: &Value) -> Option<Vec<PaneRow>> {
    let home = home_dir();
    let text = |pane: &Value, key: &str| pane[key].as_str().unwrap_or_default().to_owned();
    let rows = result["panes"].as_array()?.iter().map(|pane| PaneRow {
        id: text(pane, "id"),
        command: text(pane, "command"),
        directory: panes::shown_directory(&text(pane, "directory"), home.as_deref()),
        title: text(pane, "title"),
        paired: pane["paired"] == true,
    });
    Some(rows.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(paired: &[Tool], last_target: Option<Tool>) -> SendTargets {
        let slot = SendTargets {
            last_target,
            ..SendTargets::default()
        };
        for &tool in paired {
            let mut pairs = lock(&slot.pairs);
            let ticket = pairs.start();
            pairs.finish(Pair {
                ticket,
                tool,
                pane: "1".to_owned(),
                command: None,
            });
        }
        slot
    }

    #[test]
    fn the_paired_tool_is_the_last_used_the_only_one_or_the_multiplexer() {
        use Tool::{Kitty, Tmux, Wezterm, Zellij};
        for (paired, last, own, wanted) in [
            (&[][..], None, Some(Zellij), None),
            (&[Kitty], None, Some(Zellij), Some(Kitty)),
            (&[Kitty, Zellij], Some(Kitty), Some(Zellij), Some(Kitty)),
            (&[Kitty, Zellij], None, Some(Zellij), Some(Zellij)),
            // A send with a `pane` of its own used a tool that has none.
            (&[], Some(Wezterm), Some(Zellij), None),
            (&[Kitty], Some(Wezterm), Some(Zellij), Some(Kitty)),
            (&[Kitty, Tmux], Some(Wezterm), Some(Tmux), Some(Tmux)),
        ] {
            let tool = paired_tool(&slot(paired, last), own).unwrap();
            assert!(tool == wanted, "{paired:?} {last:?} {own:?}: {tool:?}");
        }
    }

    #[test]
    fn several_paired_and_none_of_them_the_multiplexer_s_is_no_target() {
        let slot = slot(&[Tool::Kitty, Tool::Wezterm], None);
        for own in [None, Some(Tool::Zellij)] {
            let error = paired_tool(&slot, own).unwrap_err();
            assert_eq!(error.kind(), "send.no_target");
        }
    }
}
