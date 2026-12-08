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

## Adjusted (2026-12-07, against the code)

The 2026-10-28 section stands where this does not change it.

* **Blocked: git would run on opening a file.** P86 (Andreas,
  2026-11-15, git 1's question 7) decided that git runs only when the
  reader asks for it, never on opening a file, and the "What git
  runs" paragraph of `docs/configuration.md` says so to readers.
  The reason: a repository's own configuration can name a `filter`
  driver, a program git runs for a file whose stat changed, and the
  directory may come from an archive or another person. `git diff
  HEAD -- <file>` runs that driver as `git blame` does. git 1's notes
  left it "for git 2's adjustment to settle". **Question 6 of the
  notes' re-check** asks Andreas; the recommended answer, which this
  section assumes, is (a): marks only in a repository the reader has
  asked git about in this session.
* **What that means in the code (answer a).** A slot in
  `commands/git.rs` keeps the work-tree roots of the git commands
  that succeeded in this session (`git.status`, `git.diff`,
  `git.blame`, `git.show`: the runner's follow-up, `git::open`, adds
  `codeless_fs::project_root_of(dir, dir)`); nothing is stored on
  disk. A file document whose root is in the set gets marks; when a
  root joins the set, the open documents under it get theirs. The
  review flow starts with `git.status` or `git.diff`, so the marks
  appear exactly when the reader is reviewing.
* **When the job starts: a per-turn check, not a hook in `doc.rs`.**
  Documents enter the open set by many paths (`doc.open`,
  `nav.follow`, the `sym.*` jumps, the file watcher's reload), and
  only some are commands with the jobs slot at hand.
  `Session::settle` (`crates/codeless-core/src/session.rs`) already
  runs per-turn steps (`drain_changes`, `run_hooks`, `grow`,
  `record_visits`). One more, `commands::git_marks::sync`, compares
  the open file documents (`has_file`, kind `source`, `text` or
  `markdown`; see question 10) and their revisions with the marks
  held or asked, and starts a `git.marks` job for each document whose
  revision has none, cancelling the job of an older revision of the
  same path. So `doc.open` and `doc.reload` themselves are not
  touched. This is the main loop's per-turn work: **split roles**.
* **The job.** Its worker runs what diff-document's worker runs for
  one file (the status call first, then the diff; a rename diffed
  against its old path, so a renamed file is not all added; with
  `HEAD` unborn, or for an untracked file, every line `added`, as
  `git.diff` shows it; status with `--untracked-files=no` would miss
  that, so it is the same call), shared from `commands/git_diff.rs`,
  not copied. Then `codeless_git::diff::marks`. The job's result is
  `{path, revision, marks}` with `marks` as runs (`{start, end,
  kind}`, lines from 1, end included), since a result is copied into
  `job.status` and every `finished` event and a new file of 10 000
  lines would otherwise be 10 000 entries. The job is not a command;
  its name `git.marks` makes it publish `git.finished` (the jobs
  module publishes `<namespace>.finished`), with the result in the
  event's data. A failure ends the job with its error, which the tui
  ignores.
* **The `Marks` slot is not needed.** The tui takes the marks from the
  `git.finished` event's data, as `tokens.rs` takes chunks from
  `doc.progressed`; a client that missed it asks `job.status`. The
  core keeps only what it asked for which revision (to start each job
  once).
* **The tui.** A new `crates/codeless-tui/src/marks.rs` subscribes to
  `git.*` events inside the process (as `tokens.rs::listen` does for
  `doc.*`; a finished job already wakes the loop, so no thread of its
  own) and keeps the runs by path and revision; `gutter.rs` draws the
  column; `view.rs` makes the layout narrower when the document shown
  has marks for its revision and lays it out again when that changes,
  as `set_line_numbers` does, keeping the top line. The column: one
  cell before the line numbers, or the cell and a space when numbers
  are off; a continuation row is blank. In a markdown document (if
  question 10 is answered yes) a row is marked when a source line it
  shows begins on it and is marked; `changed` beats `added` beats
  `removed` when several are. The window's frozen oracle
  (`src/window_tests/oracle/`) is not edited: its property test shows
  no document with marks.
* **The option.** `git.marks` (new, boolean, default `true`) in
  `crates/codeless-config/src/lib.rs` beside `view.line_numbers`;
  `false` starts no job and draws no column. With answer (b) to
  question 6, its default is `false` and the set of asked roots goes.
* **Files touched now:** `crates/codeless-git/src/diff.rs` (`marks`,
  `Mark`, the runs); `crates/codeless-core/src/commands/git.rs` (the
  roots asked), `commands/git_diff.rs` (the shared worker step),
  `commands/git_marks.rs` (new: the job and `sync`),
  `commands/mod.rs`, `session.rs` (one line in `settle`);
  `crates/codeless-config/src/lib.rs` (the option);
  `crates/codeless-theme/src/classes.rs`, `themes/dark.toml`,
  `light.toml` (`diff.changed`); `crates/codeless-tui/src/marks.rs`
  (new), `gutter.rs`, `view.rs`, `lib.rs`; tests
  `crates/codeless-git/tests/marks.rs`,
  `crates/codeless-core/tests/git_marks.rs`,
  `crates/codeless-tui/tests/git_marks.rs` (new, `view.render`);
  `docs/configuration.md` (the option, and "What git runs"),
  `docs/commands.md` regenerated if the option list is in it.
* **Split roles: yes** (2026-12-07; was none): the per-turn step in
  `Session::settle` is the main loop's. Opus writes the tests, the
  orchestrator checks them red, opus implements. The orchestrator
  also reviews the gating (no git before the reader asked; the
  option off starts nothing) as security-sensitive design, and runs
  `cargo xtask stress` before merging (a job per open document).
* **Points 5 → 6:** the roots asked, the per-turn check, the rename-
  aware shared worker step and the runs. Not over 8; not split (the
  tui part cannot be tested without the core's job, and the core's
  job alone shows nothing).
* **Model:** opus.
* Question 6 answered 2026-12-07: (a), marks only in a repository the
  reader has asked git about in this session (P90 in
  `docs/decisions.md`). The story is no longer blocked by it.
* Question 10 answered 2026-12-07: yes, marks in markdown too; a row
  is marked by the source lines that begin on it, the strongest kind
  winning. The markdown branch in the section above stands.

## Acceptance criteria

- [x] Property test: for any generated hunk list, `marks` gives one
      mark per added or changed line of the new file, `changed` for
      the first min(removed, added) lines of a hunk, `added` for the
      rest, and one `removed` mark at the line after a surplus of
      removed lines (the last line at the end of the file); no mark
      names a line beyond the file.
- [x] Opening a fixture file with one added line, one changed line and
      one deleted line starts a `git.marks` job (`job.list` names it),
      whose result lists the three marks at the right lines with the
      right kinds; `git.finished` is published with the job.
      Corrected 2026-12-07 (answer a to question 6): after a
      `git.status` in the fixture repository; the marks are runs
      `{start, end, kind}`.
- [x] Opening a fixture file with no uncommitted changes gives a job
      whose result has no marks; opening a file outside a repository,
      or with `git.marks = false`, starts no job. Added 2026-12-07:
      opening a file in a repository no git command has run in during
      the session starts no job (answer a to question 6); a
      `git.status` there then starts one for each file of it already
      open.
- [x] A renamed file (`git mv`, then one line edited) has one mark,
      not every line marked added; an untracked file has every line
      `added` (added 2026-12-07).
- [x] After editing the fixture file on disk and `doc.reload`, a new
      job for the new revision reports the new marks, and the tui
      draws those, never the old revision's.
- [x] `view.render` on a fixture file with a known one-line change
      shows `~` in the mark column of that line and a blank elsewhere;
      with `view.line_numbers` on, the mark column is before the
      numbers; a blame or diff document has no mark column.

## Execution notes

* **Crates:** codeless-git, codeless-core, codeless-config,
  codeless-tui, codeless-theme.
* **Commands:** none (a job `git.marks` without a command; the option
  `git.marks`).
* **Depends on:** diff-document (its worker step and parser);
  question 6 of the notes' re-check answered.
* **Model:** opus; split roles (2026-12-07).
