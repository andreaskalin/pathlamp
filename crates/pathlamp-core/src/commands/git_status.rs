//! `git.status`: the changed files of the work tree as a `results`
//! document `results:git.status`, one line per file, and as `entries[]`
//! in the job's result.

use std::path::Path;

use pathlamp_command::{CommandSpec, Context, Layer, RegisterError, Registry, Stability};
use pathlamp_fs::{LinePos, project_root_of, target_of};
use pathlamp_git::call::status_call;
use pathlamp_git::status::{Change, Entry as Changed, parse_porcelain};
use pathlamp_platform::paths;
use pathlamp_text::sanitise;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::git::{self, Built};
use super::open::Open;
use super::search::{Entry, results_document};

const ID: &str = "results:git.status";

#[derive(Deserialize, JsonSchema)]
struct StatusParams {}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "git.status",
            Layer::Primitive,
            Stability::Unstable,
            "Lists the changed files of the work tree as a job: it returns \
             the job's handle at once. The job runs `git status \
             --porcelain=v1 -z --untracked-files=all \
             --ignore-submodules=dirty` in the directory of \
             the current document's file (of a document a git command \
             made, the directory that command ran in; with no document, \
             the working directory), and opens the `results` document \
             `results:git.status`, current afterwards and replacing the \
             last one: a line for each changed file in git's order, its two \
             status columns as git prints them and the path from the \
             repository's root (`R  old -> new` for a rename), linking to \
             the file's absolute path, but for a deleted file, whose line \
             links nowhere; with no change, the one line `no changes`. A submodule is \
             listed when it is at another commit, not for changes inside \
             it. No program that the \
             repository's own configuration names is run, and nothing is \
             fetched. The \
             result is the document's info and `entries`, each with the \
             absolute `path`, `status` (`added`, `modified`, `deleted`, \
             `renamed`, `untracked` or `conflicted`), `old_path` for a \
             rename, `staged` and `unstaged`; `truncated` is true when \
             git's output was cut at 64 MiB. No git on PATH, or a \
             directory in no repository, ends the job with 1004 \
             `git.unavailable` (`reason` `missing` or `not_a_repository`); \
             any other failure of git with 1000 `git.failed`. A git that gets \
             no further, at a named pipe in the place of a file of the \
             project for instance, is ended, and the job ends with 1005 \
             `git.timeout`.",
        ),
        |context: &mut Context<'_, Open>, _: StatusParams| {
            let dir = git::directory(context);
            let root = project_root_of(&dir, &dir);
            git::start(
                context,
                "git.status",
                status_call(),
                dir,
                Box::new(move |stdout| build(&root, stdout)),
            )
        },
    )
}

fn word(change: Change) -> &'static str {
    match change {
        Change::Added => "added",
        Change::Modified => "modified",
        Change::Deleted => "deleted",
        Change::Renamed => "renamed",
        Change::Untracked => "untracked",
        Change::Conflicted => "conflicted",
    }
}

/// The results document and the result's `entries` of git's `stdout`;
/// the paths in it are relative to `root`.
fn build(root: &Path, stdout: &[u8]) -> Built {
    let status = parse_porcelain(stdout);
    let mut lines: Vec<Entry> = Vec::new();
    let mut listed: Vec<Value> = Vec::new();
    for changed in &status.entries {
        let path = absolute(root, &changed.path);
        let shown = match &changed.old_path {
            Some(old) => format!("{} -> {}", old, changed.path),
            None => changed.path.clone(),
        };
        let text = format!("{}{} {shown}", changed.index, changed.worktree);
        let target = (changed.change() != Change::Deleted)
            .then(|| target_of(&path, Some(LinePos { line: 1, col: 1 })));
        lines.push(Entry {
            // The caret form for a control character, before the
            // line is made one row.
            text: sanitise(&text).into_owned(),
            target,
        });
        listed.push(entry_json(changed, path, root));
    }
    if lines.is_empty() {
        lines.push(Entry {
            text: "no changes".to_owned(),
            target: None,
        });
    }
    let mut extra = Map::new();
    extra.insert("entries".to_owned(), Value::Array(listed));
    Built {
        document: results_document(ID.to_owned(), &lines),
        extra,
    }
}

fn entry_json(changed: &Changed, path: String, root: &Path) -> Value {
    let mut entry = json!({
        "path": path,
        "status": word(changed.change()),
        "staged": changed.staged(),
        "unstaged": changed.unstaged(),
    });
    if let Some(old) = &changed.old_path {
        entry["old_path"] = Value::String(absolute(root, old));
    }
    entry
}

fn absolute(root: &Path, relative: &str) -> String {
    paths::join(root, relative).display().to_string()
}
