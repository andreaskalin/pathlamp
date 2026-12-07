# Changed files

As a reviewer of agent-written code
I want a list of files changed in the working tree
so that I know where to look after an agent has run.

## Refinement

* Adds the `git.status` command: no required parameters, defaulting
  to the working tree the current session's root belongs to. Runs
  `git status --porcelain=v1` (stable, script-friendly format) as a
  subprocess.
* Result is a list of entries, each a path plus a status: added,
  modified, deleted, renamed (with the old path), or untracked.
  Untracked files are included — an agent creating a new file is as
  relevant to review as one editing an existing file.
* This is the layer-1/2 building block the `diff-document` and
  `gutter-marks` stories consume; it does not itself open any file.
* Synchronous: `git status` on an ordinary working tree is fast
  enough to stay well inside the one-frame budget, so no job wrapper.
* If `git` is missing or the session root is outside a working tree,
  returns error code 1004 (`data.kind` `git.unavailable`), the same
  convention as `git.blame`.
* Out of scope: turning an entry into a diff (`diff-document`) and
  any directory-pane presentation — this story only has to make the
  list reachable as data.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.** Git 1's runner
  (`commands/git.rs::run`) and job pattern; the results document
  builder `commands/search.rs::results_document(id, entries)` with
  `Entry { text, target }` and `flat` (make it `pub(crate)`; it is
  `pub(super)` today); `Open::jump_derived` to make the list current;
  the root as `sym.index` finds it (`commands/sym.rs::default_root`:
  the project root of the current document, else of the working
  directory, through `codeless_fs::project_root_of`); the results
  document's links, which `nav.follow` and Enter already open
  (`crates/codeless/tests/results_enter.rs`); `sym.references`'s
  rule that zero entries is a document with one notice line.
* **What the story got wrong or left open.**
  * The result is a `results` document, as the signatures table says,
    not a bare list: `results:git.status`, one line per entry
    (`M  src/main.rs`, `A  new.rs`, `D  gone.rs`, `R  old.rs -> new.rs`,
    `?? note.md`, the two status columns as git prints them), each
    line linking to the file's absolute path (the new path for a
    rename), current afterwards as a jump. The job's result is the
    document's info and `entries[]` (`path`, `status`: `added`,
    `modified`, `deleted`, `renamed`, `untracked`, `conflicted`;
    `old_path` for a rename; `staged`, `unstaged` booleans), so a
    script need not parse lines. With no change: one notice line
    `no changes` and empty `entries`.
  * Synchronous: no, a job (git 1's question 2).
  * `--porcelain=v1 -z --untracked-files=all` (question 5): `-z`
    gives names unquoted and NUL-separated (a rename is two records,
    new then old), so names with spaces, quotes or non-ASCII come
    through as they are; porcelain paths are relative to the
    repository root, and the root is `codeless_fs::project_root_of`,
    so no `rev-parse` call. The parser is pure in
    `codeless-git/src/status.rs`: records in, entries out.
  * The property test compared git with git. It is now a round trip:
    for any generated list of entries, formatted as porcelain `-z`
    records as git formats them, the parser gives the list back.
  * Where it runs: `git -C <root>`; the root's `.git` may be a file
    (worktree); git handles that.
* **Files touched:** `crates/codeless-git/src/status.rs` (new),
  `call.rs`, `lib.rs`; `crates/codeless-core/src/commands/git.rs`
  (registration), `commands/git_status.rs` (new), `commands/search.rs`
  (visibility of `results_document`, `Entry`, `flat`);
  `crates/codeless-core/tests/git_status.rs`,
  `crates/codeless/tests/git_status.rs` (new);
  `docs/configuration.md` (the Git section: what the list shows).
* **Split roles:** yes, by the sanitising trigger: file names from git
  are drawn (through `flat`).
* **Points 3**, unchanged. **Model:** sonnet.

## Adjusted (2026-12-07, against the code)

The 2026-10-28 section and the decisions of 2026-10-31 (P82) and
2026-11-15 (P86) stand; this holds only what changed since.

* **What exists now and is reused.** Git 1 is built:
  `crates/codeless-core/src/commands/git.rs` has the runner (`start`
  for one call whose stdout becomes a document; `start_with` with a
  `before` step on the worker), the follow-up that opens the document
  with `jump_derived` and keeps the call's directory in `GitDirs`,
  `directory(context)` (the directory a git command runs in, from the
  current document), and `failure` (git's stderr to 1004
  `git.unavailable`, 1001 `git.not_tracked`, 1001
  `git.unknown_commit`, else 1000 `git.failed`). A call is a
  `codeless_git::call::GitCall { args }`; the runner adds `--no-pager
  -c core.quotePath=false -c core.fsmonitor=false -C <dir>` and the
  environment (P86). Streams are cut at 64 MiB and the result then
  says `truncated: true`. The fixture helper is
  `crates/codeless-core/tests/git_support/mod.rs` (`Repo`), which the
  binary's and the tui's tests include with `#[path]`.
* **Stale.**
  * "`commands/search.rs` (visibility of `results_document`, `Entry`,
    `flat`)": they are `pub(super)` and every command module is a
    sibling under `commands/`, so `changes.rs`, `sym.rs`, `nav.rs`
    and `search_tree.rs` use them already. No visibility change.
  * The root. `sym.rs::default_root` moved to
    `commands/fs.rs::default_root` (the project root of the current
    document, else of the working directory). For `git.status` the
    directory is `git::directory(context)` (so that `git.status` run
    from a `git:show:` or `git:diff:` document runs where that one
    ran), and the root, for making porcelain paths absolute, is
    `codeless_fs::project_root_of(dir, dir)`. Porcelain v1 paths are
    relative to the repository root whatever the directory (git's
    manual: `status.relativePaths` is not respected), so the call can
    run in `dir`.
* **What the story got wrong or left open.**
  * **The `--branch` header.** diff-document and gutter-marks need to
    know whether `HEAD` exists: in a repository with no commit yet,
    `git diff HEAD` fails with `fatal: bad revision 'HEAD'` (checked
    with git 2.43), which `failure` would report as 1000
    `git.failed`. They also need the status of one file to find a
    rename's old path (see diff-document). So the parser in
    `codeless-git/src/status.rs` reads the `## ` header record that
    `--branch` adds (`## main`, `## main...origin/main [ahead 1]`,
    `## No commits yet on main`) and returns it beside the entries
    (`Status { unborn: bool, entries }`), and the call is
    `status --porcelain=v1 -z --branch --untracked-files=all`.
    `git.status` shows no line for the header and adds no field for
    it; the parser's round-trip property covers it.
  * **A link target is not a bare path.** A results line's target is
    read as `nav.follow` reads one: `path:line:col` at the end, and
    `%` escaped as `%25` (`commands/sym.rs` around line 1011). A
    file named `notes:12` would otherwise open `notes` at line 12.
    The target is the absolute path with `%` escaped, followed by
    `:1:1` so that what comes before is always the path (corrected
    2026-12-07 by Andreas, from `:1`: the target parser tries
    `name:line:col` first, so `a:2:1` was `a` at line 2); a test
    names a file `a:2` and one with `%`.
  * **A deleted file.** Its line (`D  gone.rs`, ` D gone.rs`) has
    nothing to open: it has no link (`target: None`), so Enter on it
    does what it does on any line without a link (question 8 of the
    notes' re-check). `git.diff path=<deleted file>` shows what was
    deleted (diff-document).
  * **How large a result gets.** `entries[]` is in the job's result,
    which `job.status` and every `job.finished` carry. A repository
    with an unignored build directory lists every file in it under
    `--untracked-files=all`. Not limited in this story; the document
    has every line. If it proves a problem in use, a cap is a bug
    story (release 2), not a silent truncation here.
  * **What git runs.** `git status` runs a repository's `filter`
    driver for files whose stat changed, as `git blame` does; it runs
    only when the reader asks (P86), so the "Git" section of
    `docs/configuration.md` names `git.status` beside `git.blame` and
    `git.show` in "What git runs".
* **Files touched now:** `crates/codeless-git/src/status.rs` (new),
  `call.rs` (`status_call`), `lib.rs`;
  `crates/codeless-core/src/commands/git.rs` (one registration line),
  `commands/git_status.rs` (new);
  `crates/codeless-core/tests/git_status.rs`,
  `crates/codeless/tests/git_status.rs` (new);
  `crates/codeless-core/tests/git.rs` (the discovery test that lists
  the `git.*` commands); `docs/configuration.md` (the Git section);
  `docs/commands.md` regenerated (`cargo xtask docs`).
* **Split roles: yes.** File names from git reach the terminal (through
  `flat` and layout), the sanitising trigger: opus writes the tests,
  the orchestrator checks them red, sonnet implements without editing
  them.
* **Points 3**, unchanged (the header record and the target escape are
  small). **Model:** sonnet (implementation), opus (tests).
* Question 8 answered 2026-12-07: yes, a deleted file's line links
  nowhere and `git.diff path=<that path>` shows the deletion. The
  criterion stands; the story is no longer waiting for the answer.

## Acceptance criteria

- [x] `codeless run git.status --wait` against a fixture repository
      with one modified, one staged and one untracked file returns the
      info of a `results` document `results:git.status` with three
      lines in git's two-column form, each linking to the file's
      absolute path (corrected 2026-12-07: `%` escaped as `%25` and
      `:1:1` after it, so that a file named `a:2` opens `a:2`;
      `:1:1`, not `:1`, corrected again 2026-12-07), and
      `entries[]` with the matching `status`, `staged` and
      `unstaged`; the document is current afterwards.
- [x] A renamed file (staged with `git mv`, then a further edit)
      reports `renamed` with `old_path` and the new path, its line
      `R  old -> new` linking to the new path.
- [x] `git.status` on a repository with no changes returns a document
      with the one notice line `no changes` and empty `entries`, not
      an error; a new file in a new directory is listed by its own
      path, not as the directory.
- [x] `git.status` outside any git repository ends its job with error
      code 1004, `data.kind` `git.unavailable`; a file name containing
      a raw ESC byte is shown with `^[` in `view.render`.
- [x] Property test: for any generated list of entries, formatted as
      `git status --porcelain=v1 -z` formats them (renames as two
      records), the parser returns the same list; with a `--branch`
      header record first (`## main`, `## No commits yet on main`) it
      also returns whether `HEAD` is unborn (added 2026-12-07).
- [x] A deleted file is listed (`D  gone.rs` staged, ` D gone.rs`
      not) with `status` `deleted` and a line that links nowhere
      (added 2026-12-07).

## Execution notes

* **Crates:** codeless-git, codeless-core.
* **Commands:** `git.status` (new).
* **Depends on:** git 1 (the runner). Before diff-document, which
  uses its parser (2026-12-07; was: parallel to it).
* **Model:** sonnet; split roles, opus writes the tests (2026-12-07).

## As built (2026-12-07)

* Split roles: opus wrote the tests (3 red commits), sonnet
  implemented without editing them. The orchestrator changed the link
  target in two tests and the criterion from `:1` to `:1:1` with
  Andreas's leave: the target parser reads `name:line:col` first, so
  a file named `a:2` linked as `a:2:1` opened `a` at line 2.
* `entries[].path` and `old_path` are absolute; untracked is
  `staged: false, unstaged: true`; `T` is `modified`, unmerged pairs
  `conflicted`, `C` (copy) `added`. Lines are sanitised in caret form
  before `flat`.
* Re-running `git.status` while its list is current runs in the
  working directory: git 2 status-refresh.
* Verified by the orchestrator: ci, clippy (both feature sets), deny,
  red 3 of 3. No stress: no thread or main-loop code; git runs through
  git 1's job runner.
