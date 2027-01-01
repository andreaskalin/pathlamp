//! The prompts that are not the command line: `search` (`/` and `?`),
//! `lines` (`&`), `find` and `filter` of a pane, and `project`.
//!
//! * `search` runs a search session of the core. Opening starts it
//!   (`search.start`, after telling the session where the view is, so
//!   that the location it returns to holds the view), every edit that
//!   changes the line has it search again as `search.update` does, but
//!   waits no longer than a turn may for the match, `prompt.accept` is
//!   `search.accept` and `prompt.abort` is `search.abort`. The line is a
//!   regular expression, but a long one is text ([`pattern_of`]). One
//!   that is not valid leaves the last valid one's search shown, and is
//!   refused when it is accepted. Accepting an empty line repeats the
//!   last accepted search ([`repeat`]).
//! * `lines` shows the lines of the document that match, with
//!   `search.filter_lines`, when it is accepted. The document is that of
//!   the document area: the directory pane, whose listing is the current
//!   document while it has focus, gives the focus back first.
//! * `filter` narrows the focused pane's list with `pane.filter` as the
//!   line changes; accepting keeps the filter, aborting clears it.
//! * `find` moves the pane to the next entry matching the line with
//!   `pane.find` when it is accepted: a find that stepped on every
//!   keystroke would run away from the entry the reader is typing
//!   towards.
//! * `project` starts a project search, `search.tree` with the line as
//!   its pattern and the presets it was opened with, when it is accepted; nothing moves
//!   before, so there is nothing to put back.

use pathlamp_core::command::{Context, Error};
use pathlamp_core::{
    check_untyped, filter_now, find_lines, is_put_back, repeat_search, search_number, show_lines,
    type_search, typed_fault,
};
use pathlamp_nav::split_position;
use pathlamp_platform::paths;
use serde_json::{Value, json};

use super::{Accepted, PromptKind, PromptState, begin, close, mirror, refused};
use crate::pane::target;
use crate::results::FILTERED;
use crate::view::ViewState;

/// The longest line of a search prompt, in bytes, that is a pattern. A
/// longer one is a paste: what it costs as a pattern has no bound.
const PATTERN_LIMIT: usize = 1024;

/// The regular expression that the line of a search prompt searches for:
/// the line itself, or the text of a long one.
fn pattern_of(line: &str) -> String {
    if line.len() <= PATTERN_LIMIT {
        return line.to_owned();
    }
    let mut pattern = String::with_capacity(2 * line.len());
    for c in line.chars() {
        if r"\.+*?()|[]{}^$".contains(c) {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern
}

/// Opens a `search`, `lines`, `find`, `filter` or `project` prompt; the line
/// starts empty.
/// A search prompt that is open starts its line again, the search from
/// where it began; opening another prompt over it ends the search first.
pub(super) fn open(
    ctx: &mut Context<'_, PromptState>,
    kind: PromptKind,
    backward: bool,
    preset: serde_json::Map<String, Value>,
) -> Result<(), Error> {
    let prompt = ctx.state_mut();
    let restart = prompt.open && prompt.kind == PromptKind::Search;
    let same = restart && kind == PromptKind::Search && prompt.backward == backward;
    let pane = match kind {
        PromptKind::Find | PromptKind::Filter => {
            let view = ctx.other_state::<ViewState>().ok_or_else(|| {
                Error::internal("prompt.no_view", "the view extension is missing")
            })?;
            Some(target(view, None)?)
        }
        _ => None,
    };
    if same {
        // Back to where the search started, with nothing typed.
        let _ = ctx.dispatch("search.update", json!({ "pattern": "" }));
    } else if kind == PromptKind::Search {
        start(ctx, backward, restart)?;
    } else if restart {
        let _ = ctx.dispatch("search.abort", json!({}));
    }
    let prompt = ctx.state_mut();
    prompt.origin = None;
    prompt.backward = backward;
    prompt.preset = preset;
    prompt.pane = pane;
    prompt.applied_text.clear();
    begin(ctx, kind);
    mirror(ctx);
    Ok(())
}

/// Starts the session at the place the view shows: the session records
/// it, with the view, for `search.abort`. A `restart` of the open prompt's
/// search goes on from where that began (`search.start` over a search).
fn start(ctx: &mut Context<'_, PromptState>, backward: bool, restart: bool) -> Result<(), Error> {
    let over = search_number(ctx.registry_mut()).filter(|_| restart);
    let mut at = None;
    if over.is_none() {
        let view = ctx.other_state::<ViewState>();
        let place = view.and_then(ViewState::tell_place_shown);
        // The search begins at the column cursor or the start of the line; the
        // session may be elsewhere in it, at a match.
        if let Some((told, _)) = place {
            let info = ctx.dispatch("session.info", json!({}))?;
            let pos = &info["location"]["pos"];
            let offset = pos["offset"].as_u64().filter(|_| pos["line"] == told.line);
            at = offset.and_then(|offset| usize::try_from(offset).ok());
        }
        // The search begins at the place shown, not where one that a command
        // left in progress did.
        let moved = ctx.dispatch("search.abort", json!({})).is_ok();
        // What the session knows is left as it is, for Escape: a location
        // with no view shows its text when it is gone back to.
        if let Some((told, known)) = place {
            // A column cursor that has not moved is where the session is, or
            // where the session's place put it: beside a match that is drawn
            // nowhere (in a link's address, a blank line without a row). The
            // session stays there, so the new search begins at the last match,
            // as `n` goes on from it and as in vim.
            let params = match told.offset {
                _ if moved || !known => Some(told.params()),
                Some(_) => None,
                None => Some(json!({ "line": told.line })),
            };
            if let Some(params) = params {
                ctx.dispatch("nav.update", params)?;
            }
        }
    }
    let direction = if backward { "backward" } else { "forward" };
    let found = ctx.dispatch(
        "search.start",
        json!({ "pattern": "", "mode": "regex", "direction": direction }),
    )?;
    let number = search_number(ctx.registry_mut());
    if let Some(view) = ctx.other_state::<ViewState>().filter(|_| number != over) {
        view.begin_search(number, &found["location"], at);
    }
    Ok(())
}

/// Hands a changed line to the open prompt's session or pane.
pub(super) fn sync(ctx: &mut Context<'_, PromptState>) {
    if ctx.state_mut().kind.is_finder() {
        super::finder::sync(ctx);
        return;
    }
    let prompt = ctx.state_mut();
    if !prompt.open || prompt.text() == prompt.applied_text {
        return;
    }
    let text = prompt.text().to_owned();
    let kind = prompt.kind;
    let pane = prompt.pane.clone();
    prompt.applied_text.clone_from(&text);
    // No match is the session's or the pane's own business.
    let _ = match kind {
        PromptKind::Search => {
            let _ = type_search(ctx.registry_mut(), &pattern_of(&text));
            return;
        }
        PromptKind::Filter => ctx.dispatch("pane.filter", json!({ "text": text, "name": pane })),
        _ => return,
    };
}

/// `prompt.accept` of one of these prompts, whose line is `line`. A
/// project prompt answers the job of its search (P75).
pub(super) fn accept(ctx: &mut Context<'_, PromptState>, line: &str) -> Result<Accepted, Error> {
    let kind = ctx.state_mut().kind;
    let mut job = None;
    if !line.is_empty() {
        let pane = ctx.state_mut().pane.clone();
        let done = match kind {
            PromptKind::Search => match typed_fault(ctx.registry_mut())? {
                Some(fault) => Err(fault),
                None => ctx.dispatch("search.accept", json!({})),
            },
            PromptKind::Lines => filter_lines(ctx, line),
            PromptKind::Find => ctx.dispatch("pane.find", json!({ "text": line, "name": pane })),
            PromptKind::Project => {
                let mut params = ctx.state_mut().preset.clone();
                resolve_path(ctx, &mut params);
                params.insert("pattern".to_owned(), json!(line));
                ctx.dispatch("search.tree", Value::Object(params))
            }
            _ => Ok(json!({})),
        };
        match done {
            Ok(started) if kind == PromptKind::Project => {
                job = started["job"].as_str().map(str::to_owned);
            }
            Ok(_) => {}
            Err(error) if is_put_back(&error) => return Err(error),
            Err(error) => return Err(refused(ctx, error)),
        }
        ctx.state_mut().accept(line);
    } else if kind == PromptKind::Search {
        repeat(ctx)?;
    } else if kind == PromptKind::Lines
        && let Err(error) = unfilter(ctx)
    {
        return Err(refused(ctx, error));
    }
    ctx.state_mut().origin = None;
    close(ctx);
    Ok(Accepted { job })
}

/// Shows the lines that match `line` of the document in the document area.
/// The directory pane gives the focus back only when the lines are found:
/// the document is then the current one, and nothing is left to refuse or to
/// wait for. A file that was closed is opened first, for a pattern that is
/// taken, and its lines are waited for; one that cannot be opened leaves the
/// pane the focus.
fn filter_lines(ctx: &mut Context<'_, PromptState>, line: &str) -> Result<Value, Error> {
    // All the options, as a search in progress gives those left out.
    let params = json!({
        "pattern": pattern_of(line), "mode": "regex", "case": "smart", "word": false,
    });
    let view = ctx.other_state::<ViewState>();
    let beside_dir = view.filter(|view| view.dir_shown());
    if let Some((path, _)) = beside_dir.and_then(|view| view.area_file()) {
        let found = find_lines(ctx.registry_mut(), &path, &params)?;
        ctx.dispatch("pane.focus", json!({ "name": "document" }))?;
        return match found {
            Some(found) => show_lines(ctx.registry_mut(), &found).map(|()| json!({})),
            None => filter_now(ctx.registry_mut(), params),
        };
    }
    ctx.dispatch("search.filter_lines", params)
}

/// Enter on an empty line of the prompt for the lines that match: on a
/// list that it made, goes to what was filtered, at the line of the
/// cursor's entry, however many filters lie on top of each other. Any
/// other document stays as it is. A filtered list of results keeps the
/// links its lines had, so there the line is found by its text, not by
/// its link ([`line_in`]).
fn unfilter(ctx: &mut Context<'_, PromptState>) -> Result<(), Error> {
    let view = ctx.other_state::<ViewState>();
    let beside_dir = view.is_some_and(|view| {
        let listed = |(path, _): (String, _)| path.starts_with(FILTERED);
        view.dir_shown() && view.area_file().is_some_and(listed)
    });
    if beside_dir {
        ctx.dispatch("pane.focus", json!({ "name": "document" }))?;
    }
    let info = ctx.dispatch("session.info", json!({}))?;
    let path = info["location"]["path"].as_str().unwrap_or_default();
    if !path.starts_with(FILTERED) {
        return Ok(());
    }
    let file = path.trim_start_matches(FILTERED).to_owned();
    if file.starts_with(RESULTS) {
        let line = line_in(ctx, &file)?;
        return go_to_filtered(ctx, &file, line);
    }
    // Nobody typed the path now: a pipe in the file's place is not read.
    check_untyped(ctx.registry_mut(), &file)?;
    // An entry is a line of the list, and each has its link: asked for by
    // itself, as a list can be long.
    let line = ctx.dispatch("view.cursor", json!({}))?["line"].take();
    let at = json!({ "line": line });
    // A list with no entry has no link, and may have no such line.
    let links = ctx.dispatch("doc.links", json!({ "range": { "start": at, "end": at } }));
    let link = links
        .ok()
        .and_then(|mut links| links["links"].get_mut(0).map(Value::take));
    let Some(link) = link else {
        return go_to_filtered(ctx, &file, None);
    };
    // The entry's link goes there, but is refused for some files, and
    // for an image's name answers without going anywhere.
    if let Some(id) = link["id"].as_str() {
        let followed = ctx.dispatch("nav.follow", json!({ "link": id }));
        if followed.is_ok_and(|followed| followed["kind"] == "location") {
            return Ok(());
        }
    }
    go_to_filtered(ctx, &file, link["target"].as_str().and_then(line_of))
}

/// What the id of a list of results begins with: no path of a file does,
/// since those are absolute.
const RESULTS: &str = "results:";

/// The line of the open list `list` that the cursor's line of the current
/// one, a filtered list of it, is: the first with its text and, when it is
/// a link, its link's target, which is what makes two entries one when a
/// list is made again. `None` when the current list, or `list`, has no
/// such line.
fn line_in(ctx: &mut Context<'_, PromptState>, list: &str) -> Result<Option<u64>, Error> {
    let line = ctx.dispatch("view.cursor", json!({}))?["line"].take();
    let shown = ctx.dispatch("doc.text", json!({}))?["text"].take();
    let whole = ctx.dispatch("doc.text", json!({ "path": list }))?["text"].take();
    let at = line.as_u64().and_then(|line| usize::try_from(line).ok());
    let text = at.and_then(|at| shown.as_str()?.lines().nth(at.checked_sub(1)?));
    let (Some(text), Some(whole)) = (text, whole.as_str()) else {
        return Ok(None);
    };
    let alike: Vec<u64> = whole
        .lines()
        .zip(1u64..)
        .filter_map(|(other, number)| (other == text).then_some(number))
        .collect();
    let (Some(&first), Some(&last)) = (alike.first(), alike.last()) else {
        return Ok(None);
    };
    let at = json!({ "line": line });
    let params = json!({ "range": { "start": at, "end": at } });
    let entry = ctx.dispatch("doc.links", params)?["links"][0]["target"].take();
    if entry.is_null() {
        return Ok(Some(first));
    }
    // Past the first character of the last, so that its link is in it.
    let end = json!({ "line": last, "col": 2 });
    let range = json!({ "start": { "line": first }, "end": end });
    let params = json!({ "path": list, "range": range });
    let links = ctx.dispatch("doc.links", params)?;
    let mut links = links["links"].as_array().into_iter().flatten();
    Ok(links.find_map(|link| {
        let number = link["source"]["start"]["line"].as_u64()?;
        let same = link["target"] == entry && alike.binary_search(&number).is_ok();
        same.then_some(number)
    }))
}

/// The line a link's `target` names.
fn line_of(target: &str) -> Option<u64> {
    let (_, position) = split_position(target);
    position.split(':').nth(1)?.parse().ok()
}

/// Goes to `file` at `line`, and without a line when there is none or
/// the file no longer has it.
fn go_to_filtered(
    ctx: &mut Context<'_, PromptState>,
    file: &str,
    line: Option<u64>,
) -> Result<(), Error> {
    if let Some(line) = line
        && ctx
            .dispatch("nav.goto", json!({ "path": file, "line": line }))
            .is_ok()
    {
        return Ok(());
    }
    ctx.dispatch("nav.goto", json!({ "path": file }))?;
    Ok(())
}

/// Enter on an empty search line: the last search accepted in the document
/// once more, from where the cursor was, in the direction of the prompt.
/// With none to repeat, or no match, the prompt closes all the same, and the
/// view goes back as when the search is cancelled.
fn repeat(ctx: &mut Context<'_, PromptState>) -> Result<(), Error> {
    let backward = ctx.state_mut().backward;
    let number = search_number(ctx.registry_mut());
    let view = ctx.other_state::<ViewState>();
    let from = view.and_then(|view| view.search_took_at(number?));
    match repeat_search(ctx.registry_mut(), backward, from) {
        Err(error) if !is_put_back(&error) => {
            close(ctx);
            Err(refused(ctx, error))
        }
        done => done,
    }
}

/// Makes a relative preset `path` one under the project root of the
/// current document (`fs.root`), not under the working directory; an
/// absolute one stays as it is.
fn resolve_path(ctx: &mut Context<'_, PromptState>, params: &mut serde_json::Map<String, Value>) {
    let Some(path) = params.get("path").and_then(Value::as_str) else {
        return;
    };
    if std::path::Path::new(path).is_absolute() {
        return;
    }
    let Ok(answer) = ctx.dispatch("fs.root", json!({})) else {
        return;
    };
    if let Some(root) = answer["root"].as_str() {
        let joined = paths::join(std::path::Path::new(root), path);
        params.insert("path".to_owned(), json!(joined.to_string_lossy()));
    }
}

/// `prompt.abort` of one of these prompts.
pub(super) fn abort(ctx: &mut Context<'_, PromptState>) {
    let prompt = ctx.state_mut();
    let kind = prompt.kind;
    let pane = prompt.pane.clone();
    prompt.origin = None;
    close(ctx);
    let _ = match kind {
        PromptKind::Search => ctx.dispatch("search.abort", json!({})),
        PromptKind::Filter => ctx.dispatch("pane.filter", json!({ "text": "", "name": pane })),
        _ => return,
    };
}
