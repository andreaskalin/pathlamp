//! The panes of the viewer's own multiplexer session, for a pick: the
//! zellij pane list (`zellij action list-panes --json --all`) read into
//! [`Pane`]s ([`parse_zellij`]), their order ([`order`]), the rows of
//! the `results` document ([`rows`]), and the check made before a
//! pairing and before each send ([`find`], [`check`]).
//!
//! Pure: the list's bytes come in, panes, rows and verdicts come out.
//! Running the list call belongs to `pathlamp-core`.

use std::path::Path;

use pathlamp_text::sanitise;
use serde_json::Value;

use crate::send::{Call, Input};

/// The most bytes of list output that are read: 1 MiB.
pub const LIMIT: usize = 1 << 20;

/// The longest title shown, in characters.
const TITLE_LIMIT: usize = 60;

/// The programs whose panes come first.
const AGENTS: [&str; 5] = ["claude", "codex", "gemini", "aider", "opencode"];

/// One pane of the list, every string made safe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pane {
    /// `terminal_N`: the only field a pick binds to.
    pub id: String,
    /// The command the pane was started with, as zellij reports it.
    pub command: String,
    /// The pane's working directory.
    pub directory: String,
    /// The pane's title: a label any program in the pane can set.
    pub title: String,
    /// The name of the pane's tab.
    pub tab: String,
}

/// Why a pane list cannot be read: 1004 `send.panes_unreadable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// The output is over 1 MiB.
    TooLong,
    /// The output is not the JSON expected.
    NotExpected,
}

/// What the check before a send found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The pane is there, and its command is the one recorded.
    Ready,
    /// The pane is not a listed terminal pane: 1004 `send.pane_gone`.
    Gone,
    /// The pane runs another command than the one recorded when it was
    /// paired: 1004 `send.pane_changed`.
    Changed { recorded: String, now: String },
}

/// `text` made safe for the screen: control and bidi characters made
/// visible, and the line and tab characters sanitising lets through
/// replaced too, so a string is one visible run.
fn safe(text: &str) -> String {
    sanitise(text)
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect()
}

/// The number `value` names as a pane id: a JSON number, or the digits
/// of a string.
fn number(value: &Value) -> Option<u64> {
    match value {
        Value::Number(n) => n.as_u64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    }
}

/// The number of the id `id`, `terminal_N` or `%N`.
fn id_number(id: &str) -> Option<u64> {
    let digits = id.strip_prefix('%').unwrap_or(id);
    pane_number(digits)
}

/// The number of `pane`, `terminal_N` or `N`.
fn pane_number(pane: &str) -> Option<u64> {
    let digits = pane.strip_prefix("terminal_").unwrap_or(pane);
    number(&Value::String(digits.to_owned()))
}

fn text(entry: &Value, key: &str) -> String {
    entry
        .get(key)
        .and_then(Value::as_str)
        .map(safe)
        .unwrap_or_default()
}

fn pane_of(entry: &Value, own: Option<u64>) -> Option<Pane> {
    let entry = entry.as_object().map(|_| entry)?;
    if entry.get("is_plugin") == Some(&Value::Bool(true))
        || entry.get("exited") == Some(&Value::Bool(true))
    {
        return None;
    }
    let n = number(entry.get("id")?)?;
    if own == Some(n) {
        return None;
    }
    Some(Pane {
        id: format!("terminal_{n}"),
        command: text(entry, "pane_command"),
        directory: text(entry, "pane_cwd"),
        title: text(entry, "title").chars().take(TITLE_LIMIT).collect(),
        tab: text(entry, "tab_name"),
    })
}

/// The terminal panes in zellij's `output` that have not exited, but
/// the viewer's own (`own`, the value of `ZELLIJ_PANE_ID`).
pub fn parse_zellij(output: &[u8], own: Option<&str>) -> Result<Vec<Pane>, Unreadable> {
    if output.len() > LIMIT {
        return Err(Unreadable::TooLong);
    }
    let Ok(Value::Array(entries)) = serde_json::from_slice::<Value>(output) else {
        return Err(Unreadable::NotExpected);
    };
    let own = own.and_then(pane_number);
    Ok(entries.iter().filter_map(|e| pane_of(e, own)).collect())
}

/// Whether the program of `command` (its first word, without the
/// directory) is a known agent.
fn is_agent(command: &str) -> bool {
    let program = command.split_whitespace().next().unwrap_or("");
    let name = program.rsplit('/').next().unwrap_or("");
    AGENTS.contains(&name)
}

/// Orders `panes`: those whose command's program is a known agent
/// first, then those whose directory is under `root`, then by id.
pub fn order(panes: &mut [Pane], root: &Path) {
    panes.sort_by_key(|pane| {
        (
            !is_agent(&pane.command),
            !Path::new(&pane.directory).starts_with(root),
            id_number(&pane.id).unwrap_or(u64::MAX),
        )
    });
}

/// The lines of the `results` document: a first line on how to pair,
/// then one line per pane, in the order given; the tool is taken from
/// the first pane's id; `paired` is marked, and a
/// directory under `home` is shown relative to it.
pub fn rows(panes: &[Pane], paired: Option<&str>, home: Option<&Path>) -> Vec<String> {
    let tmux = panes.first().is_some_and(|pane| pane.id.starts_with('%'));
    rows_for(if tmux { "tmux" } else { "zellij" }, panes, paired, home)
}

/// Like [`rows`], the first line naming `tool`, the tool listed.
pub fn rows_for(
    tool: &str,
    panes: &[Pane],
    paired: Option<&str>,
    home: Option<&Path>,
) -> Vec<String> {
    let mut lines = vec![format!(
        "Pair with a pane: user.send_pane tool={tool} pane=ID (the title is a label a program can set)"
    )];
    for pane in panes {
        let mark = if paired == Some(pane.id.as_str()) {
            " (paired)"
        } else {
            ""
        };
        let directory = shown_directory(&pane.directory, home);
        lines.push(format!(
            "{}{mark}  {}  {directory}  {}",
            pane.id, pane.command, pane.title
        ));
    }
    lines
}

/// `directory` as it is shown: relative to `home` when it is under it.
pub fn shown_directory(directory: &str, home: Option<&Path>) -> String {
    match home.and_then(|h| Path::new(directory).strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => directory.to_owned(),
    }
}

/// The pane of `panes` that `pane` names: `terminal_N` or `N` for a
/// zellij pane, `%N` for a tmux pane, never one of the other tool.
pub fn find<'a>(panes: &'a [Pane], pane: &str) -> Option<&'a Pane> {
    if pane.starts_with('%') {
        return panes.iter().find(|p| p.id == pane);
    }
    let n = pane_number(pane)?;
    panes.iter().find(|p| pane_number(&p.id) == Some(n))
}

/// The check before a send to `pane`: it must be in `panes`, and, when
/// a command was `recorded` at pairing, run that command.
pub fn check(panes: &[Pane], pane: &str, recorded: Option<&str>) -> Verdict {
    let Some(found) = find(panes, pane) else {
        return Verdict::Gone;
    };
    match recorded {
        Some(recorded) if recorded != found.command => Verdict::Changed {
            recorded: recorded.to_owned(),
            now: found.command.clone(),
        },
        _ => Verdict::Ready,
    }
}

/// The call that lists zellij's panes: `zellij action list-panes --json
/// --all`.
pub fn list_call() -> Call {
    Call {
        argv: ["zellij", "action", "list-panes", "--json", "--all"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        input: Input::Nothing,
        cleanup: false,
    }
}

/// The characters a marker starts and ends with: ASCII, not a
/// hexadecimal digit, not a control character, and none of the
/// characters of tmux's format syntax.
const MARKER_ENDS: (char, char) = ('~', '^');

/// The fields of one tmux record, in the order the format asks for them.
const TMUX_FIELDS: [&str; 6] = [
    "pane_id",
    "pane_dead",
    "pane_current_command",
    "pane_current_path",
    "pane_title",
    "window_name",
];

/// The marker of one tmux list call made with `digits`: the 16
/// hexadecimal digits of `digits` between two fixed characters. It
/// separates the fields of a record and ends each record.
pub fn tmux_marker(digits: u64) -> String {
    format!("{}{digits:016x}{}", MARKER_ENDS.0, MARKER_ENDS.1)
}

/// The call that lists the panes of the viewer's own tmux session:
/// `tmux list-panes -s -F FORMAT`, the marker of `digits` in `FORMAT`:
/// one before each field and one ending the record.
pub fn tmux_list_call(digits: u64) -> Call {
    let marker = tmux_marker(digits);
    let mut format = marker.clone();
    for field in TMUX_FIELDS {
        format.push_str(&format!("#{{{field}}}{marker}"));
    }
    Call {
        argv: ["tmux", "list-panes", "-s", "-F"]
            .into_iter()
            .map(str::to_owned)
            .chain([format])
            .collect(),
        input: Input::Nothing,
        cleanup: false,
    }
}

/// Whether `id` is a tmux pane id, `%N`.
pub fn is_tmux_id(id: &str) -> bool {
    id.strip_prefix('%')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The panes in tmux's `output` of [`tmux_list_call`]`(digits)` that
/// are not dead, but the viewer's own (`own`, the value of `TMUX_PANE`).
///
/// The output is cut at the call's marker, never at line ends: text in
/// a pane cannot hold the marker, so it cannot end a field or a record.
/// A record with another number of fields, an id that is not `%N`, or
/// anything but a line feed between records makes it all unreadable.
pub fn parse_tmux(output: &[u8], digits: u64, own: Option<&str>) -> Result<Vec<Pane>, Unreadable> {
    if output.len() > LIMIT {
        return Err(Unreadable::TooLong);
    }
    if output.is_empty() {
        return Ok(Vec::new());
    }
    let text = String::from_utf8_lossy(output);
    let marker = tmux_marker(digits);
    let tokens: Vec<&str> = text.split(marker.as_str()).collect();
    // Per record: its marker, then a field and a marker for each field.
    let per_record = TMUX_FIELDS.len() + 1;
    if tokens.len() % per_record != 1 || !tokens[0].is_empty() {
        return Err(Unreadable::NotExpected);
    }
    let records = tokens.len() / per_record;
    let mut panes = Vec::new();
    for (n, record) in tokens[1..].chunks(per_record).enumerate() {
        let (fields, after) = record.split_at(TMUX_FIELDS.len());
        let last = n + 1 == records;
        if after[0] != "\n" && !(last && after[0].is_empty()) {
            return Err(Unreadable::NotExpected);
        }
        if !is_tmux_id(fields[0]) {
            return Err(Unreadable::NotExpected);
        }
        if fields[1] == "1" || own == Some(fields[0]) {
            continue;
        }
        panes.push(Pane {
            id: fields[0].to_owned(),
            command: safe(fields[2]),
            directory: safe(fields[3]),
            title: safe(fields[4]).chars().take(TITLE_LIMIT).collect(),
            tab: safe(fields[5]),
        });
    }
    Ok(panes)
}
