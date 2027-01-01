//! `git.blame`: the blame of a file as a `blame` document
//! `git:blame:<absolute path>`, one `line` block per line of the file
//! with its gutter in front.

use std::path::{Path, PathBuf};

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_fs::project_root_of;
use pathlamp_git::blame::{blame_call, blame_document, parse_incremental};
use pathlamp_text::sanitise;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Map;

use super::doc::{current, not_a_file, read_file, refuse_away, resolve};
use super::git::{self, Built};
use super::open::Open;
use crate::stream::{STDIN, leads_to_pipe};

#[derive(Deserialize, JsonSchema)]
struct BlameParams {
    /// The file to blame; the current document when omitted.
    path: Option<String>,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "git.blame",
            Layer::Primitive,
            Stability::Unstable,
            "Blames the file `path`, the current document's file when \
             omitted, as a job: it returns the job's handle at once. The \
             job runs `git blame --incremental` in the file's directory \
             (with `--ignore-revs-file` when the repository root has a \
             `.git-blame-ignore-revs`) and opens the result as the `blame` \
             document `git:blame:<absolute path>`, current afterwards and \
             replacing an earlier blame of the same file: one line block \
             per line of the file, with the commit's short id, the author \
             and the author date in front of it. A line not committed yet \
             shows `00000000 Not Committed Yet`. No program that the \
             repository's own configuration names is run, and nothing is \
             fetched. The result is the \
             document's info. No `doc.opened` is published for it. With no \
             `path` and no document, the error is 1001 `doc.no_current`; \
             standard input, a pipe, a directory or a generated document is 1003 \
             `doc.not_a_file`; a file git does not track ends the job with \
             1001 `git.not_tracked`; no git on PATH, or a file in no \
             repository, with 1004 `git.unavailable` (`reason` `missing` \
             or `not_a_repository`); any other failure of git with 1000 \
             `git.failed`. A git that gets no further, at a named pipe in the \
             place of a file of the project for instance, is ended, and the \
             job ends with 1005 `git.timeout`.",
        ),
        |context: &mut Context<'_, Open>, p: BlameParams| {
            let path = match p.path {
                Some(path) => {
                    let path = resolve(&path)?;
                    if path == STDIN || leads_to_pipe(&path) || Path::new(&path).is_dir() {
                        return Err(not_a_file(&path));
                    }
                    path
                }
                None => {
                    let open = context.state_mut();
                    let document = current(open)?;
                    if !open.has_file(document) {
                        return Err(not_a_file(&document.path));
                    }
                    refuse_away(open.sight(), &document.path)?;
                    document.path.clone()
                }
            };
            let file = PathBuf::from(&path);
            let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
            let root = project_root_of(&file, &dir);
            let list = root.join(".git-blame-ignore-revs");
            let leads = context.state_mut().sight().leads(&list, &root);
            let ignore_revs = leads.away().is_none() && list.is_file();
            let call = blame_call(&file, &root, ignore_revs);
            let id = format!("git:blame:{path}");
            let before_path = path.clone();
            git::start_with(
                context,
                "git.blame",
                call,
                dir,
                move || read_file(&before_path),
                move |text, stdout| {
                    let ranges = parse_incremental(stdout).map_err(|e| {
                        Error::internal(
                            "git.failed",
                            format!("git blame: {}", sanitise(&e.to_string())),
                        )
                    })?;
                    let mut document = blame_document(&path, &text, &ranges);
                    document.path = id;
                    document.language =
                        pathlamp_source::detect_language(&path, text.text()).map(str::to_owned);
                    Ok(Built {
                        document,
                        extra: Map::new(),
                    })
                },
            )
        },
    )
}
