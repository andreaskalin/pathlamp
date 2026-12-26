//! What the viewer says of a finished user command or hook (ext 1,
//! `status-line`): the status line's message slot.
//!
//! The client keeps this from the session's `user.finished` events, as
//! [`crate::reload`] keeps its message from `doc.reloaded`: the event
//! carries the job's status (`command`, `state`, `result?`, `error?`),
//! the result being `{exit, stdout, stderr, truncated, status?,
//! commands?}`. A hook's job is a user command's and publishes the same
//! event, its `command` being `hook:<event>`; it is told the same way.
//!
//! A pairing (`user.send_pane`) and a pane list (`user.send_panes`)
//! run no program of the reader's: their results have no `exit`.
//!
//! What is said, by what the job came to:
//!
//! * a timeout (error `user.timeout`): `<command>: timed out`;
//! * a hook whose program is not there (error `user.program_missing`,
//!   told once per hook by the core): `<command>: program missing`;
//! * a refused pairing or send (an error of a kind `send.*`): the
//!   error's message;
//! * a pairing: `paired with <pane> (<command>)`, without the brackets
//!   for a pane with no command; a pane list: nothing;
//! * a nonzero `exit`: `<command>: exit <n>`, then `: ` and the first
//!   line of stderr when there is one (`exit` is `null` when a signal
//!   ended the program: `ended by a signal`);
//! * `exit` 0 with failed `commands` lines: `<command>: <k> line(s)
//!   failed: ` and the first failure's message;
//! * `exit` 0 with something on stderr: that line alone, for stderr is
//!   the channel that is never ignored; it comes before a `status`;
//! * `exit` 0 with a `status`: the status;
//! * anything else: nothing, the message shown stays.
//!
//! The text is program output. It is cut to its first line here, and
//! `ViewState::set_message` cleans it (control and bidi characters
//! replaced) before the status line cuts it to the room and draws it,
//! cleaning it again.

use std::sync::mpsc::Receiver;

use crate::view::ViewState;
use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use serde_json::Value;

/// The session's `user.finished` events, once subscribed.
#[derive(Default)]
pub(crate) struct UserOutput {
    events: Option<Receiver<Published>>,
}

/// Subscribes the client to the session's `user.finished` events, once.
pub(crate) fn subscribe(session: &mut Session) {
    if view_of(session).user_output.events.is_some() {
        return;
    }
    let events = session
        .registry()
        .bus()
        .subscribe_in_process("user.finished");
    view_of(session).user_output.events = Some(events);
}

/// Sets the status line's message when a user command or hook finished
/// since the last dispatch and has something to say.
pub(crate) fn refresh(session: &mut Session) {
    subscribe(session);
    let told = view_of(session)
        .user_output
        .events
        .iter()
        .flat_map(Receiver::try_iter)
        .filter_map(|event| message(&event.data))
        .last();
    if let Some(told) = told {
        view_of(session).set_message(Some(told));
    }
}

/// The first line of `text`, trimmed.
fn first_line(text: &str) -> &str {
    text.trim().lines().next().unwrap_or("").trim()
}

/// The status line's message for a result without `exit`: a pairing's
/// names the pane, first so that it stays when the line is cut.
fn paired(result: &Value) -> Option<String> {
    let pane = result["pane"].as_str()?;
    Some(match first_line(result["command"].as_str()?) {
        "" => format!("paired with {pane}"),
        command => format!("paired with {pane} ({command})"),
    })
}

/// The status line's message for a `user.finished` event's data.
fn message(data: &Value) -> Option<String> {
    let command = data["command"].as_str()?;
    if data["state"] == "error" {
        return match data["error"]["data"]["kind"].as_str() {
            Some("user.timeout") => Some(format!("{command}: timed out")),
            Some("user.program_missing") => Some(format!("{command}: program missing")),
            Some(kind) if kind.starts_with("send.") => {
                let message = first_line(data["error"]["message"].as_str()?);
                Some(message.to_owned())
            }
            _ => None,
        };
    }
    let result = data.get("result")?;
    let Some(exit) = result.get("exit") else {
        return paired(result);
    };
    let stderr = first_line(result["stderr"].as_str().unwrap_or(""));
    match exit.as_i64() {
        Some(0) => {}
        Some(code) => {
            return Some(match stderr {
                "" => format!("{command}: exit {code}"),
                line => format!("{command}: exit {code}: {line}"),
            });
        }
        None => return Some(format!("{command}: ended by a signal")),
    }
    let failed = result["commands"]["failed"].as_array();
    if let Some(failed) = failed.filter(|failed| !failed.is_empty()) {
        let first = failed[0]["error"].as_str().map_or("", first_line);
        let (k, lines) = (
            failed.len(),
            if failed.len() == 1 { "line" } else { "lines" },
        );
        return Some(format!("{command}: {k} {lines} failed: {first}"));
    }
    if !stderr.is_empty() {
        return Some(stderr.to_owned());
    }
    let status = first_line(result["status"].as_str().unwrap_or(""));
    (!status.is_empty()).then(|| status.to_owned())
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn done(result: Value) -> Value {
        json!({"command": "user.x", "state": "done", "result": result})
    }

    #[test]
    fn a_hook_is_told_by_its_name() {
        let data = json!({"command": "hook:doc.opened", "state": "done",
            "result": {"exit": 2, "stderr": "bad\nworse\n"}});
        assert_eq!(
            message(&data).as_deref(),
            Some("hook:doc.opened: exit 2: bad")
        );
    }

    #[test]
    fn a_status_is_trimmed_to_its_first_line() {
        let data = done(json!({"exit": 0, "status": "\n  128 words  \nmore\n"}));
        assert_eq!(message(&data).as_deref(), Some("128 words"));
    }

    #[test]
    fn a_signal_is_told() {
        let data = done(json!({"exit": null, "stderr": ""}));
        assert_eq!(message(&data).as_deref(), Some("user.x: ended by a signal"));
    }

    #[test]
    fn stderr_comes_before_a_status_and_a_failure_before_both() {
        let both = done(json!({"exit": 0, "stderr": "warn\n", "status": "ok"}));
        assert_eq!(message(&both).as_deref(), Some("warn"));
        let failing = done(json!({"exit": 0, "stderr": "warn", "status": "ok",
            "commands": {"ran": 0, "failed": [{"line": 1, "text": "t", "error": "why\nmore"}]}}));
        assert_eq!(
            message(&failing).as_deref(),
            Some("user.x: 1 line failed: why")
        );
    }

    #[test]
    fn a_hook_whose_program_is_missing_is_told_by_its_name() {
        let data = json!({"command": "hook:doc.opened", "state": "error",
            "error": {"code": 1004, "message": "m", "data": {"kind": "user.program_missing"}}});
        assert_eq!(
            message(&data).as_deref(),
            Some("hook:doc.opened: program missing")
        );
    }

    #[test]
    fn a_pairing_is_told_by_its_pane_and_command_and_a_pane_list_is_not() {
        let paired = done(
            json!({"tool": "zellij", "pane": "terminal_2", "command": "claude",
            "directory": "/"}),
        );
        assert_eq!(
            message(&paired).as_deref(),
            Some("paired with terminal_2 (claude)")
        );
        let unnamed = done(json!({"tool": "zellij", "pane": "terminal_2", "command": ""}));
        assert_eq!(message(&unnamed).as_deref(), Some("paired with terminal_2"));
        assert_eq!(message(&done(json!({"panes": [], "path": "p"}))), None);
    }

    #[test]
    fn a_refusal_of_a_send_is_told_with_its_message() {
        let error = json!({"command": "user.send_tmux", "state": "error",
            "error": {"code": 1004, "message": "gone\nmore", "data": {"kind": "send.pane_gone"}}});
        assert_eq!(message(&error).as_deref(), Some("gone"));
    }

    #[test]
    fn other_errors_and_cancellations_say_nothing() {
        let error = json!({"command": "user.x", "state": "error",
            "error": {"code": 1000, "message": "m", "data": {"kind": "x"}}});
        assert_eq!(message(&error), None);
        assert_eq!(
            message(&json!({"command": "user.x", "state": "cancelled"})),
            None
        );
    }
}
