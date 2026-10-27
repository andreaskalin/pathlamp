//! `nav.visited`: the distinct files visited in the project, newest
//! first. [`Open`] queues the file documents that become current; the
//! session [`record`]s them, stamped with the time, onto the list of
//! the project the file is in, which is read from
//! `<state>/visited/<project key>.json` the first time its project is
//! touched and written after each change (see [`crate::state`]). Without
//! a state directory the lists live for the session. `nav.visited`
//! answers for the project of the current document, else of the working
//! directory.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_nav::{Visit, Visited};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::fs::{default_root, project_root};
use super::open::Open;
use crate::state::{self, StateDir};

const KIND: &str = "visited";

/// The visited lists of the projects touched in this session, by
/// project key.
#[derive(Default)]
pub(crate) struct Lists {
    lists: HashMap<String, Visited>,
}

/// One entry as kept in the state file.
#[derive(Serialize, Deserialize, JsonSchema)]
struct Entry {
    path: String,
    last_visited_at: u64,
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

#[derive(Serialize, JsonSchema)]
struct Listed {
    /// Most recently visited first, each file once.
    entries: Vec<Entry>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn list<'a>(lists: &'a mut Lists, dir: Option<&Path>, key: &str) -> &'a mut Visited {
    lists.lists.entry(key.to_owned()).or_insert_with(|| {
        let kept: Vec<Entry> = dir
            .map(|dir| state::read(dir, KIND, key))
            .unwrap_or_default();
        Visited::from_entries(kept.into_iter().map(|entry| Visit {
            path: entry.path,
            at: entry.last_visited_at,
        }))
    })
}

fn save(list: &Visited, dir: Option<&Path>, key: &str) {
    let Some(dir) = dir else {
        return;
    };
    let kept: Vec<Entry> = entries(list);
    let _ = state::write(dir, KIND, key, &kept);
}

fn entries(list: &Visited) -> Vec<Entry> {
    list.entries()
        .iter()
        .map(|visit| Entry {
            path: visit.path.clone(),
            last_visited_at: visit.at,
        })
        .collect()
}

/// Puts the `paths` visited, oldest first, onto the list of each one's
/// project, and writes each list changed.
fn apply(paths: Vec<String>, lists: &mut Lists, dir: Option<&Path>) {
    let at = now();
    for path in paths {
        let key = codeless_fs::project_key(&project_root(Path::new(&path)));
        let visited = list(lists, dir, &key);
        visited.push(&path, at);
        save(visited, dir, &key);
    }
}

/// Takes what the session's [`Open`] queued and records it. The session
/// calls this after every command.
pub(crate) fn record(registry: &mut Registry) {
    let Some(paths) = registry.state_mut::<Open>().map(Open::take_visits) else {
        return;
    };
    if paths.is_empty() {
        return;
    }
    let dir = registry
        .state::<StateDir>()
        .and_then(|state| state.0.clone());
    if let Some(lists) = registry.state_mut::<Lists>() {
        apply(paths, lists, dir.as_deref());
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Lists::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "nav.visited",
            Layer::Session,
            Stability::Unstable,
            "Lists the distinct files visited in this project, most recently \
             visited first: `entries`, each with its `path` and \
             `last_visited_at` (Unix seconds). A file counts when it becomes \
             the current document by any command; directories, results and \
             moving within a file do not. Kept between sessions per project \
             when there is a state directory; a file deleted since is still \
             listed.",
        ),
        |context: &mut Context<'_, Open>, _: NoParams| {
            let paths = context.state_mut().take_visits();
            let root = default_root(context.state_mut());
            let key = codeless_fs::project_key(&root);
            let dir: Option<PathBuf> = context
                .other_state::<StateDir>()
                .and_then(|state| state.0.clone());
            let lists = context
                .other_state::<Lists>()
                .expect("the visited slot is inserted at registration");
            apply(paths, lists, dir.as_deref());
            Ok::<Listed, Error>(Listed {
                entries: entries(list(lists, dir.as_deref(), &key)),
            })
        },
    )
}
