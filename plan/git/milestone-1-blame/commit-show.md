# Showing a commit

As a reviewer of agent-written code
I want to open the commit behind a blame line, and then its parent
so that I can follow a change back through history without leaving
codeless.

## Refinement

* Adds the `git.show` command: params `{ id }`, where `id` is any
  commit-ish git accepts (a full or short sha, `HEAD`, a blame
  boundary id). Runs `git show <id>` as a subprocess.
* The result is a document of kind `text`: the commit message and the
  unified diff, exactly as git prints them, sanitised before it
  reaches any client like any other viewed content. It is
  deliberately not parsed into hunks or highlighted in this
  milestone — that richer rendering is the `diff` document kind,
  which arrives with milestone 2's diff-document story. `git.show`'s
  name and parameters stay the same when that lands; only the shape
  of the returned document gets richer.
* The commit's parent id is exposed in the document (or the command
  result) so that "blame the parent" in the demo is
  `git.show id=<parent-id>` with no extra lookup command. A commit
  with no parent (the boundary commit) reports an empty parent list,
  not an error.
* An unknown or malformed `id` returns error code 1001 (not found),
  not a generic failure.
* This command is synchronous: `git show` on a single commit does not
  approach the one-frame budget the way streaming blame can, so it
  does not need the job machinery.
* Out of scope: any TUI key binding that opens a commit from the
  blame gutter — that is a later, tui-track story; this story only
  has to make the command reachable.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * This story builds the runner every git command uses, in the
    module git-crate left empty: `commands/git.rs::run(call:
    &GitCall) -> Result<Vec<u8>, Error>`, over ext 1's
    `codeless_platform::spawn::run` (argv, environment pairs, stdin
    closed, both streams captured, own group; `wait_timeout` and
    `kill_group`). It builds the argv from the call (`git -C <dir>
    --no-pager -c core.quotePath=false <args>`), sets
    `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0` and `LC_ALL=C`,
    waits in slices while the job is not cancelled, and maps the
    outcome: program not found 1004 `git.unavailable` (`reason`
    `missing`); exit 128 and `not a git repository` on stderr 1004
    (`reason` `not_a_repository`); exit 128 and `bad object`,
    `unknown revision` or `ambiguous argument` 1001
    `git.unknown_commit`; `no such path` 1001 `git.not_tracked`;
    anything else 1000 `git.failed` with `data.stderr` (first 4 KiB,
    sanitised). `GitCall` lives in `codeless-git/src/call.rs` as pure
    data, with one constructor per command (`show_call(id)` here).
    The cap on the captured output is none for git (the milestone's
    note on ext 1's cap).
  * The job: `jobs::spawn` from a `register_with_context` handler
    (`commands/sym.rs::start_index` is the pattern); `when_done` does
    `Open::jump_derived(document)`; the job's result is the document's
    info as `doc.open` gives it (`DocInfo::of`) plus `parents[]`.
  * The document: `Document::from_text("git:show:<id>", text)` of
    kind `text`, as `doc.open` makes plain text. Sanitising is
    layout's (`codeless-layout/src/builder.rs`) and `doc.text`'s; the
    document's text keeps the bytes.
  * The id's safety: `--end-of-options` before it and an id that
    starts with `-` refused as -32602 `git.invalid_id` before anything
    runs (the milestone's security notes).
* **What the story got wrong or left open.**
  * Synchronous: no. It is a job (question 2); the demo line gains
    `--wait`.
  * "Byte-for-byte what `git show` prints": with `--format=raw`
    (question 6), which is git's own output and carries the parents as
    `parent <sha>` header lines, parsed by a pure
    `codeless_git::show::parents(text)`; no second git call. The
    arguments: `show --format=raw --no-color --no-ext-diff
    --end-of-options <id>`.
  * "Sanitised before it reaches any client": not where it happens.
    The last criterion now checks `codeless render` (what is drawn)
    and `doc.text` (what a script gets), both of which sanitise.
  * `has_file` (`core/src/watch.rs`) must not treat `git:show:<id>`
    as a file on disk: paths starting with `git:` are excluded (the
    kind is `text` here). `doc.reload` on it is 1003 `doc.not_a_file`.
  * `codeless_source::parse_ansi` (P58) could colour it in git's
    colours with `--color=always`; not done unless question 6 says
    so.
* **Files touched:** `crates/codeless-git/src/call.rs`, `show.rs`
  (new), `lib.rs`; `crates/codeless-core/src/commands/git.rs` (the
  runner, registration), `commands/git_show.rs` (new),
  `core/src/watch.rs`; `crates/codeless-platform/src/spawn.rs` only
  if the output cap is not a per-call choice when ext 1 lands;
  `crates/codeless-core/tests/git_support/mod.rs` (new, shared with
  blame-view: whichever merges first creates it), `tests/git_show.rs`
  (new), `crates/codeless/tests/git_show.rs` (new).
* **Split roles:** yes, by the sanitising trigger: a commit's diff is
  drawn. The first agent writes the red tests, the second implements.
* **Points 3 → 4:** the runner, the error mapping and the argument
  safety are this story's and every later command's.
* **Model:** opus (the subprocess pattern and its safety; the guide's
  "anything touching ... sanitising").

## Adjusted (2026-11-15, re-checked against the code)

* **Stale: ext 1 is merged, and the cap is per call.**
  `codeless_platform::spawn::RunSpec` has `limit` (the most bytes kept
  of each captured stream), so `codeless-platform` is not touched. The
  program is found as user commands find theirs
  (`commands/user.rs::resolve`): `spawn::resolve("git", home, PATH)`,
  which searches the absolute directories of `PATH` only, never the
  working directory; `None` is 1004 `git.unavailable`, reason
  `missing`. The spec: `stdin: Input::Closed`, both streams
  `Output::Capture`, `own_group: true`. The worker's loop is
  `commands/user.rs::start`'s: `wait_timeout` in slices,
  `kill_group` when `Worker::is_cancelled`.
* **Stale: `when_done` cannot open the document.** Its hook is
  `FnOnce() + Send` and gets no registry, so it cannot reach `Open`.
  Ext 1 added what is needed: `Jobs::after`, a follow-up
  `FnOnce(&mut Registry, Value) -> Value` that the session runs on the
  main thread before the job finishes. The worker leaves the built
  `Document` in an `Arc<Mutex<Option<Document>>>` and returns a small
  value; the follow-up takes it, calls `Open::jump_derived`, and
  returns the job's result (`DocInfo::of` plus `parents`). A cancelled
  or failed job's follow-up is dropped unrun, which is what the last
  criterion asks. The runner offers this once, for blame-view too:
  `commands/git.rs` gets a `start(context, command, call, build)`
  where `build` turns git's stdout into the document and the result.
* **Stale: a `text` document is taken for a file in more places than
  `has_file`.** With the path `git:show:<id>` and the kind `text`:
  `commands/open.rs::insert` puts it in `entered`, so `doc.opened` is
  published and the reader's hooks run on it (ext 1);
  `Open::note_visit` records it as a visited file, which is kept
  across sessions; `commands/user_context.rs::is_file` gives it to a
  user command as the document's file; and through `watch::has_file`
  it would be watched, reloaded, opened in the editor (ext 2) and
  handed to `user.open_with`. One test serves all: `watch::has_file`
  is false for a path that starts with `git:`, and `open.rs` and
  `user_context.rs` ask the same question instead of keeping lists of
  their own.
* **Stale: `codeless render` cannot show it.** `codeless render` opens
  a file with `doc.open`. What is drawn is checked with
  `codeless_layout::render_plain` on the session's current document
  (core depends on layout), and `doc.text path=git:show:<id>` works as
  it is: it gives any open document's text by its id. The document is
  built with `Document::from_text`, never `doc.rs::parse_text`, which
  would read the SGR sequences of a diff as colours (P58).
* **Which directory.** `git -C <dir>`: the directory of the current
  document's file; for a current `git:blame:<path>` or
  `git:show:<id>` document, the directory the job that made it used
  (kept beside the document's id in the git slot), so that the demo's
  chain stays in one repository; with nothing open, the session's
  working directory.
* **Arguments** (question 7 of the milestone's notes): `show
  --format=raw --no-color --no-ext-diff --no-textconv
  --no-show-signature --end-of-options <id>`, and the runner adds
  `-c core.fsmonitor=false` to every call. All are accepted by git
  2.43. **Cap** (question 8): `limit` is 64 MiB a stream; a `show`
  that is cut is shown as far as it goes with `truncated: true` in
  the result.
* **Tests and the reader's git configuration.** A test inside the
  process cannot set `PATH` or `HOME`, and under plain `cargo test`
  codeless's git reads the developer's `~/.gitconfig`. So:
  `git_support` runs every git of the fixture with
  `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1` and the
  identity and dates in the environment; the core tests assert what
  no configuration changes (parents, the message, a `+` line, the
  errors); and the tests that compare with git's own output, that need
  an empty `PATH`, or that need a hostile `~/.gitconfig`
  (`color.ui = always`, `core.pager`, `diff.external` and
  `log.showSignature = true`, none of which may change the result) are
  binary tests through `crates/codeless/tests/common::codeless()`,
  which can set the child's environment.
* **Checked against git 2.43.** An unknown name is `fatal: ambiguous
  argument '<id>': unknown revision or path not in the working tree`,
  exit 128; a diff keeps a raw ESC byte of the file; the id of a blob
  or a tree prints no header, so `parents` is empty.
* **Files touched now:** `crates/codeless-git/src/call.rs`, `show.rs`
  (git-crate made them; `lib.rs` is not edited);
  `crates/codeless-core/src/commands/git.rs` (the runner),
  `commands/git_show.rs` (new), `commands/mod.rs` (one `mod` line),
  `commands/open.rs`, `commands/user_context.rs`, `src/watch.rs`;
  `crates/codeless-core/tests/git_support/mod.rs` (new, this story
  creates it), `tests/git_show.rs` (new),
  `crates/codeless/tests/git_show.rs` (new); `docs/commands.md`
  (generated, see blame-parser on the merge). Not
  `codeless-platform`.
* **Acceptance criteria:** the first, third and fifth are restated and
  one is added (the document is not a file).
* **Split roles:** yes, as before (git's output is drawn). The test
  agent writes the red tests, the fixture helper included; the
  orchestrator checks them red; the second agent implements without
  editing them.
* **Points 4 → 5:** the places that take a `text` document for a file,
  and the tests' isolation from the reader's git configuration.
* **Model:** opus for both agents.

## Acceptance criteria

- [x] `codeless run git.show id=<fixture-commit> --wait` returns the
      info of a `text` document `git:show:<id>`, current afterwards,
      whose `doc.text` is what `git show --format=raw --no-color` prints
      for that commit (the message and the diff included), sanitised;
      the same with a `~/.gitconfig` that sets `color.ui = always`,
      `core.pager`, `diff.external` and `log.showSignature = true` (a
      binary test, which sets the child's `HOME`; restated 2026-11-15).
- [x] The document is not a file: after `git.show`, no `doc.opened`
      was published for it, it is not among the visited files,
      `doc.reload`, the editor command and `user.open_with` on it are
      1003 `doc.not_a_file`, and a user command run on it gets no file
      (added 2026-11-15).
- [x] The result's `parents` lists the commit's parent id(s); for the
      fixture repository's root commit it is empty; for a merge
      commit it has two.
- [x] `git.show id=<some-non-commit-string>` ends its job with error
      code 1001 `git.unknown_commit`; `git.show id=--output=x` is
      refused at dispatch with -32602 `git.invalid_id` and no file
      named `x` appears; outside a repository the job ends 1004
      `git.unavailable`, reason `not_a_repository`, and with an empty
      `PATH` reason `missing` (a binary test; restated 2026-11-15).
- [x] Given a blame result's commit id for a line, `git.show` on that
      id and then on the id it reports as parent both succeed,
      exercising the "open, then open the parent" chain through
      `codeless ctl ... --wait` against a headless session.
- [x] A fixture commit whose diff contains a raw ESC byte:
      `codeless_layout::render_plain` of the session's document shows
      `^[` and `doc.text` returns the caret form, never the byte; the
      JSON of the result escapes it (restated 2026-11-15: `codeless
      render` opens files only).
- [x] `job.cancel` on a running `git.show` ends it `cancelled` and no
      document appears.

## As built (2026-12-05)

* **codeless-git.** `call::show_call(id)` is the argument list of the
  2026-11-15 adjustment; `show::parents(text)` reads the `parent` lines
  of the header (from a first `commit` line to the first empty line),
  so a blob or a tree, whose output has no `commit` line, has none.
* **The runner, `commands/git.rs`.** `start(context, command, call,
  dir, build)`: the directory is a parameter (`directory(context)`
  gives the rule of "Which directory"), so that blame-view can run in
  its file's directory whatever is current. Everything runs on the
  worker: git is found with `spawn::resolve` on `PATH` (none is 1004
  `git.unavailable`, `reason` `missing`), started with `--no-pager -c
  core.quotePath=false -c core.fsmonitor=false -C <dir>` and the three
  variables, stdin closed, 64 MiB a stream, own group; waited for in
  50 ms slices, `kill_group` on cancel. A nonzero exit is mapped from
  stderr: `not a git repository` 1004 (`reason` `not_a_repository`,
  `path`), `no such path` / `does not exist in` / `exists on disk, but
  not in` 1001 `git.not_tracked`, `bad object` / `unknown revision` /
  `ambiguous argument` 1001 `git.unknown_commit`, else 1000
  `git.failed` with `data.stderr` (first 4 KiB, sanitised). `build`
  turns stdout into the document and the result's extra fields on the
  worker; the follow-up (`Jobs::after`) takes it from an
  `Arc<Mutex<Option<_>>>`, calls `Open::jump_derived`, keeps the
  directory beside the document's id in the `GitDirs` slot (pruned to
  the open documents) and returns `DocInfo::of` plus the extras, with
  `truncated: true` only when stdout was cut.
* **`git.show`, `commands/git_show.rs`.** An empty id, or one that
  starts with `-`, is -32602 `git.invalid_id` before any job starts.
  The document is `Document::from_text("git:show:<id>",
  TextStore::from_bytes(stdout))`; `parents` is the extra field.
* **Not a file.** `watch::has_file` is false for a path starting
  `git:`; `Open::insert` (entered, so `doc.opened`) asks `kind ==
  Directory || has_file`, `Open::note_visit` and
  `user_context::prepare` ask `has_file`; `user_context::is_file` is
  gone.

## Execution notes

* **Crates:** codeless-git, codeless-core.
* **Commands:** `git.show` (new).
* **Depends on:** git-crate. Parallel to blame-parser; blame-view
  waits for this story's runner.
* **Model:** opus.
