# Change marks in the gutter

As a reviewer of agent-written code
I want added, changed and removed lines marked in the gutter while
reading the file normally
so that I see what changed without switching to a separate diff view.

## Refinement

* Adds a per-line change-status option to `codeless-layout`, the same
  way `docs/architecture.md` already treats line numbers as a layout
  option: given the hunk data from `git.diff` for the open file, mark
  each gutter line `added`, `changed` (a line present on both sides
  but different) or `removed` (a deletion anchored at the following
  surviving line, since a removed line has no position of its own in
  the current file).
* The change data comes from the same `git.diff` parsing the
  diff-document story built; this story does not add a second way of
  computing hunks. No new command is added — the normal document view
  simply carries an extra, optional layer of gutter data when the
  open file is inside a git working tree with uncommitted changes.
* When the file has no git changes, or is outside a working tree, the
  gutter carries no marks and behaves exactly as it does today — this
  is a strict addition, not a change to files with nothing to mark.
* The file must be re-diffed on reload (`doc.reload`) so marks stay
  correct as an agent keeps editing; a stale mark pointing at a line
  that no longer differs is the failure mode this guards against.
* Out of scope: the diff document itself and hunk navigation, both
  covered by the other stories in this milestone; this story is only
  the gutter over the *normal* view.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.** The line-number gutter is the
  client's column, not layout's (`crates/codeless-tui/src/gutter.rs`:
  `width`, `numbered`, `draw`; the layout is made that much narrower,
  `view.rs::gutter`); the marks are a second column drawn the same
  way. The diff parser and hunks of diff-document
  (`codeless_git::diff::parse`); the highlighting job's start on open
  and reload (`crates/codeless-tui/src/tokens.rs`: the client acts
  when it holds nothing for the document's revision) as the pattern
  for when marks are asked, and its subscription to `doc.*` events as
  the pattern for `git.*` events; a job with a name that is no
  command (`doc.highlight` in `core/src/highlight.rs`), with
  `job.status` giving its result; `doc.reload` and the watcher's
  reload on change (`core/src/watch.rs`, `doc.reloaded` with the new
  revision); options in `codeless-config` (`docs/configuration.md`
  shows the shape; `view.line_numbers` is the precedent for a view
  option the tui reads, `tokens.rs` for a core-started job per
  document).
* **What the story got wrong or left open.**
  * "A per-line change-status option to `codeless-layout`": no,
    `codeless-layout` is not touched. The marks are per-line data the
    core computes and the tui draws (the milestone's question 4).
  * Where the data comes from: a core job `git.marks` (no command),
    started on `doc.open` and on every `doc.reload` of a file document
    whose path is inside a git working tree
    (`codeless_fs::project_root_of` finds `.git`), when the option
    `git.marks` (new, default on) is set; its worker runs `git diff
    --no-color --no-ext-diff HEAD -- <path>` and the pure
    `codeless_git::diff::marks(hunks) -> Vec<Mark { line, kind }>`,
    `kind` one of `added`, `changed`, `removed`: in a hunk, the first
    min(removed, added) lines are `changed`, further added lines
    `added`, and a surplus of removed lines one `removed` mark at the
    line that follows them (at the end of the file, the last line).
    The result `{path, revision, marks}` is kept in a `Marks` slot by
    path and revision, so a client that asks again gets it, and
    `git.finished` names the job; the tui reads `job.status` for it,
    keeps the marks for the document's revision, and draws them. A
    failure (no git, outside a repository, untracked) is a job that
    ends with its error, which the tui ignores: no marks, no message.
  * Looks: one cell before the line numbers (or alone when numbers
    are off), `+` for added, `~` for changed, `-` for removed, in the
    classes `diff.added`, `diff.changed` (new), `diff.removed`; a
    continuation row of a wrapped line has a blank. The option
    `git.marks = false` draws no column; a document that is not a
    file on disk, or a blame or diff document, never has one.
  * "Re-diffed on reload": each reload starts a new job for the new
    revision, so marks of an old revision are never drawn (the tui
    compares revisions, as `tokens.rs` does). The tui never calls
    `git.diff` (that opens a diff document).
  * `view.render` is the tui's: the criterion holds, through the
    virtual client, once the job has finished (the test waits for
    `git.finished`).
* **Files touched:** `crates/codeless-git/src/diff.rs` (`marks`),
  `crates/codeless-core/src/commands/git.rs`, `commands/git_marks.rs`
  (new: the job, the `Marks` slot), `commands/doc.rs` (start on open
  and reload), `crates/codeless-config` (the option `git.marks`),
  `crates/codeless-tui/src/gutter.rs`, `view.rs`, a new
  `crates/codeless-tui/src/marks.rs` (the subscription and what is
  kept), `crates/codeless-theme/src/classes.rs` and the theme files
  (`diff.changed`), `crates/codeless-core/tests/git_marks.rs`,
  `crates/codeless/tests/git_marks.rs` (new, `view.render`),
  `docs/configuration.md` (the option).
* **Split roles:** none: fixed glyphs are drawn, nothing of git's
  text; layout's source mapping is not touched (the column is outside
  the layout).
* **Points 3 → 5:** the core job, the option, the slot, the tui
  column and the reload path were not counted.
* **Model:** opus (cross-cutting: core, config, tui).

## Acceptance criteria

- [ ] Property test: for any generated hunk list, `marks` gives one
      mark per added or changed line of the new file, `changed` for
      the first min(removed, added) lines of a hunk, `added` for the
      rest, and one `removed` mark at the line after a surplus of
      removed lines (the last line at the end of the file); no mark
      names a line beyond the file.
- [ ] Opening a fixture file with one added line, one changed line and
      one deleted line starts a `git.marks` job (`job.list` names it),
      whose result lists the three marks at the right lines with the
      right kinds; `git.finished` is published with the job.
- [ ] Opening a fixture file with no uncommitted changes gives a job
      whose result has no marks; opening a file outside a repository,
      or with `git.marks = false`, starts no job.
- [ ] After editing the fixture file on disk and `doc.reload`, a new
      job for the new revision reports the new marks, and the tui
      draws those, never the old revision's.
- [ ] `view.render` on a fixture file with a known one-line change
      shows `~` in the mark column of that line and a blank elsewhere;
      with `view.line_numbers` on, the mark column is before the
      numbers; a blame or diff document has no mark column.

## Execution notes

* **Crates:** codeless-git, codeless-core, codeless-config,
  codeless-tui, codeless-theme.
* **Commands:** none (a job `git.marks` without a command; the option
  `git.marks`).
* **Depends on:** diff-document.
* **Model:** opus.
