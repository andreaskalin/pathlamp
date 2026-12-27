//! `git.show`: a commit, or any object git can show, as a `diff`
//! document `git:show:<id>`: git's own `--format=raw` output, whose
//! header gives the parents, its lines classed as `git.diff`'s.

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_git::call::show_call;
use pathlamp_git::show::{parents, show_document};
use pathlamp_text::{TextStore, sanitise};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Map;

use super::git::{self, Built};
use super::open::Open;

#[derive(Deserialize, JsonSchema)]
struct ShowParams {
    /// What to show: any name git accepts for a commit or another
    /// object (a full or short id, `HEAD~1`, `main:notes.txt`). It may
    /// not start with `-`.
    id: String,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "git.show",
            Layer::Primitive,
            Stability::Unstable,
            "Shows the commit `id`, or any object git names so, as a job: it \
             returns the job's handle at once. The job runs `git show \
             --format=raw` in the directory of the current document's file \
             (of a document a git command made, the directory that command \
             ran in; with no document, the working directory), and opens \
             its output, message and diff as git prints them, as the `diff` \
             document `git:show:<id>`, current afterwards and replacing one \
             of the same id: one line block per line, the commit's header \
             lines classed `diff.meta`, its message `diff.context`, and each \
             file's diff classed as `git.diff`'s. No program that the \
             repository's own configuration names is run, and nothing is \
             fetched. The result is the document's info and \
             `parents`, the commit's parent ids, empty for a root commit or \
             an object that is no commit; `truncated` is true when git's \
             output was cut at 64 MiB. An `id` starting with `-` is -32602 \
             `git.invalid_id`; an id git does not know ends the job with \
             1001 `git.unknown_commit`; no git on PATH, or a directory in no \
             repository, with 1004 `git.unavailable` (`reason` `missing` or \
             `not_a_repository`); any other failure of git with 1000 \
             `git.failed`, whose `stderr` is the start of what git said. A \
             git that gets no further, at a named pipe in the place of a file \
             of the project for instance, is ended, and the job ends with \
             1005 `git.timeout`.",
        ),
        |context: &mut Context<'_, Open>, p: ShowParams| {
            if p.id.is_empty() || p.id.starts_with('-') {
                return Err(Error::invalid_params(
                    "git.invalid_id",
                    format!("`{}` is not an id git.show accepts", sanitise(&p.id)),
                ));
            }
            let dir = git::directory(context);
            let id = p.id.clone();
            git::start(
                context,
                "git.show",
                show_call(&p.id),
                dir,
                Box::new(move |stdout| {
                    let text = TextStore::from_bytes(stdout);
                    let mut extra = Map::new();
                    extra.insert("parents".to_owned(), parents(text.text()).into());
                    Built {
                        document: show_document(&id, text.text()),
                        extra,
                    }
                }),
            )
        },
    )
}
