//! `git.diff`: a file's changes against `HEAD` as a `diff` document
//! `git:diff:<absolute path>`, one `line` block per line of git's
//! unified diff.
//!
//! The job makes two git calls, in order: the status of the work tree,
//! which says whether the file is untracked, renamed (and from where)
//! or in a repository with no commit; then, but for a file that is all
//! new, the diff of `HEAD` against the work tree. A file that is all
//! new is shown from its own text, as one hunk of added lines.

use std::path::{Component, Path, PathBuf};

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_fs::project_root_of;
use pathlamp_git::call::{diff_call, status_call};
use pathlamp_git::diff::{diff_document, diff_document_added, parse};
use pathlamp_git::status::{Change, parse_porcelain};
use pathlamp_model::{Document, DocumentKind};
use pathlamp_platform::paths;
use pathlamp_platform::spawn::Captured;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::doc::{current, not_a_file, read_file, resolve_gone};
use super::git::{self, Built, Runner};
use super::open::Open;
use crate::stream::{STDIN, leads_to_pipe};

/// What the id of a `git.diff` document starts with.
const PREFIX: &str = "git:diff:";

#[derive(Deserialize, JsonSchema)]
struct DiffParams {
    /// The file to diff; when omitted, the current document's file, or
    /// on a diff document, the file it is the diff of.
    path: Option<String>,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "git.diff",
            Layer::Primitive,
            Stability::Unstable,
            "Diffs the file `path` against `HEAD`, staged and unstaged \
             changes together, as a job: it returns the job's handle at \
             once. With no `path` it diffs the current document's file; on \
             a diff document, that document's file again, which refreshes \
             it. The job runs `git status` in the file's directory, then \
             `git diff --no-color --no-ext-diff --no-textconv \
             --ignore-submodules=dirty -M HEAD` for the file (and a renamed file's old path, so that git \
             finds the rename), and opens the `diff` document \
             `git:diff:<absolute path>`, current afterwards and replacing \
             an earlier diff of the same file: one line block per line of \
             git's unified diff, a hunk line's marker and code in spans of \
             their own. An untracked file, or any file in a repository \
             with no commit, is shown from its own text as one hunk of \
             added lines, without the second call; a file deleted from \
             the work tree as one hunk of removed lines; a binary file as \
             git's one `Binary files ... differ` line; an unchanged file \
             as the one line `no changes`. No program that the \
             repository's own configuration names is run, and nothing is \
             fetched. The result is the document's \
             info, with the absolute `old_path` of a renamed file; \
             `truncated` is true when git's output was cut at 64 MiB. No \
             document is published as opened. With no `path` and no \
             document, the error is 1001 `doc.no_current`; standard \
             input, a pipe, a directory or another generated document is 1003 \
             `doc.not_a_file`; a path that does not exist and that git \
             has no change for is 1001 `doc.not_found`; no git on PATH, \
             or a file in no repository, ends the job with 1004 \
             `git.unavailable` (`reason` `missing` or \
             `not_a_repository`); any other failure of git with 1000 \
             `git.failed`. A git that gets no further, at a named pipe in the \
             place of a file of the project for instance, is ended, and the \
             job ends with 1005 `git.timeout`.",
        ),
        |context: &mut Context<'_, Open>, p: DiffParams| {
            let path = match p.path {
                Some(path) => {
                    let path = resolve_gone(&path)?;
                    if path == STDIN || leads_to_pipe(&path) || Path::new(&path).is_dir() {
                        return Err(not_a_file(&path));
                    }
                    path
                }
                None => {
                    let open = context.state_mut();
                    let document = current(open)?;
                    match document.path.strip_prefix(PREFIX) {
                        Some(file) if document.kind == DocumentKind::Diff => file.to_owned(),
                        _ if open.has_file(document) => document.path.clone(),
                        _ => return Err(not_a_file(&document.path)),
                    }
                }
            };
            let file = PathBuf::from(&path);
            let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
            let root = project_root_of(&dir, &dir);
            git::start_calls(context, "git.diff", dir, move |git| {
                build(git, &path, &root)
            })
        },
    )
}

/// What the status of the work tree and, but for a file that is all
/// new, git's diff say of a file: the step `git.diff` and the
/// `git.marks` job share.
pub(super) enum FileChange {
    /// Untracked, or in a repository with no commit: every line is new,
    /// and git was not asked for a diff.
    New,
    /// Git's diff of the file against `HEAD`, with the absolute old path
    /// of a renamed file.
    Diff {
        stdout: Captured,
        old_path: Option<PathBuf>,
    },
}

/// Runs the status call in the work tree at `root`, then, but for a
/// file that is all new, the diff of the file `path` (absolute) against
/// `HEAD`, a renamed file diffed against its old path so that git finds
/// the rename. A path that does not exist and that git has no change
/// for is the error a read gives.
pub(super) fn file_change(git: &Runner<'_>, path: &str, root: &Path) -> Result<FileChange, Error> {
    let status = parse_porcelain(&git.run(&status_call())?.bytes);
    let relative = relative(Path::new(path), root);
    let entry = status
        .entries
        .iter()
        .find(|entry| relative.as_deref() == Some(entry.path.as_str()));
    if status.unborn || entry.is_some_and(|e| e.change() == Change::Untracked) {
        return Ok(FileChange::New);
    }
    if !Path::new(path).exists() && entry.is_none() {
        // Nothing of the name, and nothing git knows changed: the error
        // a read gives.
        read_file(path)?;
    }
    let old = entry.and_then(|e| e.old_path.as_deref());
    let named = |relative: &str| format!(":(top,literal){relative}");
    let current = relative.as_deref().map_or_else(|| path.to_owned(), named);
    let call = diff_call(&current, old.map(named).as_deref());
    Ok(FileChange::Diff {
        stdout: git.run(&call)?,
        old_path: old.map(|old| paths::join(root, old)),
    })
}

/// The diff of the file `path` (absolute) in the work tree at `root`,
/// from [`file_change`].
fn build(git: &Runner<'_>, path: &str, root: &Path) -> Result<Built, Error> {
    let mut extra = Map::new();
    let (document, text) = match file_change(git, path, root)? {
        FileChange::New => {
            let text = read_file(path)?;
            (diff_document_added(path, text.text()), Some(text))
        }
        FileChange::Diff { stdout, old_path } => {
            if let Some(old) = old_path {
                extra.insert(
                    "old_path".to_owned(),
                    Value::String(old.display().to_string()),
                );
            }
            if stdout.truncated {
                extra.insert("truncated".to_owned(), Value::Bool(true));
            }
            let diff = String::from_utf8_lossy(&stdout.bytes);
            let document = diff_document(path, &diff, &parse(&diff));
            let text = if Path::new(path).exists() {
                read_file(path).ok()
            } else {
                None
            };
            (document, text)
        }
    };
    let text = text.as_ref().map_or("", |t| t.text());
    Ok(Built {
        document: finished(document, path, text),
        extra,
    })
}

/// `document` with its path set to its id, so that opening it never
/// replaces the file's own document, and with the language of the file
/// `path` whose text is `text`.
fn finished(mut document: Document, path: &str, text: &str) -> Document {
    document.path = document.id.clone();
    document.language = pathlamp_source::detect_language(path, text).map(str::to_owned);
    document
}

/// `path` relative to `root`, its parts joined with `/` as git writes a
/// path; `None` when it is not under `root`.
fn relative(path: &Path, root: &Path) -> Option<String> {
    let rest = paths::below(path, root)?;
    let parts: Option<Vec<String>> = rest
        .components()
        .map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    parts.map(|parts| parts.join("/"))
}
