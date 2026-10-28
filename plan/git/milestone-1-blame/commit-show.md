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

## Acceptance criteria

- [ ] `codeless run git.show id=<fixture-commit> --wait` returns the
      info of a `text` document `git:show:<id>`, current afterwards,
      whose `doc.text` is what `git show --format=raw --no-color` prints
      for that commit (the message and the diff included), sanitised.
- [ ] The result's `parents` lists the commit's parent id(s); for the
      fixture repository's root commit it is empty; for a merge
      commit it has two.
- [ ] `git.show id=<some-non-commit-string>` ends its job with error
      code 1001 `git.unknown_commit`; `git.show id=--output=x` is
      refused at dispatch with -32602 `git.invalid_id` and no file
      named `x` appears; outside a repository the job ends 1004
      `git.unavailable`.
- [ ] Given a blame result's commit id for a line, `git.show` on that
      id and then on the id it reports as parent both succeed,
      exercising the "open, then open the parent" chain through
      `codeless ctl ... --wait` against a headless session.
- [ ] A fixture commit whose diff contains a raw ESC byte: `codeless
      render` of the document shows `^[` and `doc.text` returns the
      caret form, never the byte; the JSON of the result escapes it.
- [ ] `job.cancel` on a running `git.show` ends it `cancelled` and no
      document appears.

## Execution notes

* **Crates:** codeless-git, codeless-core, codeless-platform (only if
  the output cap needs a per-call choice).
* **Commands:** `git.show` (new).
* **Depends on:** git-crate; ext 1's user-commands (`spawn::run`).
  Parallel to blame-parser; blame-view waits for this story's runner.
* **Model:** opus.
