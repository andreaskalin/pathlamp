# Milestone 1 — Blame

Goal: see who last changed each line of a file, and follow a line back
through history by opening the commit behind it and then its parent.
This is the first place `codeless-git` and the `git` namespace exist.

Phase: 5
Depends on: code/milestone-1.

Demo:
```
codeless ctl git.blame path=src/main.rs --wait
codeless ctl git.show id=<commit-id-from-blame-gutter> --wait
codeless ctl git.show id=<parent-id-from-that-commit> --wait
```

(`--wait` on the `git.show` lines: every git command is a job, see
Adjusted.)

## Design notes (apply to all stories)

* The commands `git.blame`, `git.show`, `git.status` and `git.diff`
  are the whole `git` namespace for this track. The namespace itself
  is reserved by `docs/command-api.md` (`Later: sym, lsp, git`); no
  other command name in this namespace is introduced without a
  contract change.
* `git.blame` runs `git blame --incremental`, which streams results
  commit by commit rather than line by line. A partial blame document
  is progress, not an error: the view fills in as blocks arrive, and
  the command is a job — the demo's `--wait` waits for the job and
  prints its final result, the way `docs/command-api.md` describes for
  any command whose work can outlast a frame.
* If `git` is not on `$PATH`, or the file is outside a git working
  tree, blame is unavailable and says so with error code 1004
  (unavailable: capability or tool missing) rather than failing
  silently or crashing.
* The gutter shows a short commit id, the author, and the line's age.
  Age is relative ("3 days ago") only as rendered on screen; the
  underlying document carries the absolute committer timestamp, so
  tests that check gutter text fix the clock instead of depending on
  wall time.
* `git.show` renders a commit as a `text`-kind document in this
  milestone: the commit message and the unified diff from `git show`,
  sanitised like any other viewed content. It does not yet parse the
  diff into hunks or highlight it — that arrives with the `diff`
  document kind in milestone 2. The command's name and parameters do
  not change when that richer rendering lands.

## Adjusted (2026-10-28, against the code)

Each story carries its own section. What applies to the milestone:

* **Nothing of this track exists yet.** There is no `codeless-git`
  crate, no `git` command, no `blame` or `diff` document kind
  (`codeless_model::DocumentKind` in `crates/codeless-model/src/lib.rs`
  has `Markdown, Source, Text, Table, Directory, Results, Help`), and
  no code calls the `git` program (`grep '"git"' crates` finds
  nothing). What exists and carries the milestone: the jobs framework
  (`crates/codeless-core/src/jobs/mod.rs`: `jobs::register`, or a
  `register_with_context` handler that spawns on the `Jobs` slot as
  `commands/sym.rs::start_index` does, with `when_done` for what a
  finished job changes in the session; `--wait`, `job.status` and
  `job.cancel` then work with no new code); derived documents
  (`commands/open.rs::Open::jump_derived` replaces an open document of
  the same path and jumps to it, as `sym.references` and `search.tree`
  do); the project root (`codeless_fs::project_root_of`, the nearest
  ancestor with `.git`, a file for worktrees too); the results
  document builder (`commands/search.rs::results_document` with
  `flat`, which sanitises each line); `Document::from_text` (one `line`
  block per line); the language of a path
  (`codeless_source::detect_language`); the highlighting job
  (`core/src/highlight.rs::units` highlights the whole of a `source`
  document and the fences of any other kind; a new kind needs a branch
  there); sanitising, which happens in layout
  (`codeless-layout/src/builder.rs` calls `sanitise` on every run) and
  in `doc.text`, never in the model: a document's text store keeps the
  bytes as read, so "sanitised in the returned document" is not how the
  code works, and the stories' sanitising criteria now test what is
  drawn (`view.render`, `codeless render`) and what `doc.text` gives.
* **Where git runs (the design notes, corrected).** The crate table
  says `codeless-git` runs git and may depend on model and text only;
  running a program is `codeless-platform`'s job (ext 1, P69: the
  child-process mechanics live in `codeless_platform::spawn`). The
  split that fits both: `codeless-git` is a pure crate, like
  `codeless-keymap`: the argument lists of each git call as data
  (`GitCall { args, dir }`), the parsers (incremental blame, the raw
  show header, porcelain status, unified diff), the document builders
  and the date formatting; `codeless-core`'s `commands/git.rs` runs a
  call through `codeless_platform::spawn::run` inside a job worker and
  maps the outcome to errors. `spawn::run` is ext 1's (user-commands:
  argv, environment pairs, stdin closed, stdout and stderr captured on
  threads, `wait_timeout`, `kill_group`); it is not on main yet
  (`crates/codeless-platform/src/spawn.rs` has `start` only), so **git
  1 starts after ext 1's user-commands has merged**. Two things git
  needs of it: the 1 MiB cap per stream of ext 1's question 5 must be
  a choice per call (blame of a long file and `show` of a large commit
  exceed it; if ext 1 ships the cap fixed, commit-show adds the
  parameter), and the directory: there is no working-directory
  parameter, and none is needed, `git -C <dir>` does it. The crate
  table's row needs its wording changed (question 1); `codeless-core`
  may already depend on `codeless-git`.
* **Jobs, all of them.** The notes make `git.show` (and git 2's
  `git.status` and `git.diff`) synchronous, "well inside the one-frame
  budget". That is true of `codeless run`, which has no loop, and not
  of the viewer: `git status` on a large or cold repository, `git
  show` of a big commit and `git diff` of a long file all take longer
  than a frame, and the hard rule allows no command to hold the loop
  that long. Every git command is a job (question 2): the dispatch
  returns `{job, state: "running"}`, the worker runs git and parses,
  `when_done` puts the document into the session on the main thread,
  `git.finished` is published, and `--wait` gives scripts what the
  demo shows. The demo's `git.show` lines gain `--wait`.
* **The shape of a blame document (question 3).** The stories leave
  it open where the commit, author and date of a line live, and
  "rendered at render time" needs a client that draws a gutter; this
  milestone has no tui story and the demo is `codeless ctl`. The
  recommended shape needs no model change and is visible today: a
  document of kind `blame` whose text is the annotated file, one
  `line` block per file line, each line `<8-char id> <author, padded
  to the widest in the file, at most 20> <YYYY-MM-DD> │ <the line>`,
  with the gutter parts as spans classed `blame.id`, `blame.author`,
  `blame.date` (three new element classes, styled in both built-in
  themes) and the separator classed `rule`, and the code as a plain
  span. Line numbers and positions are then the file's, one to one
  (`view.goto target=line`, marks and search work unchanged), layout
  sanitises the author names, `doc.text` gives the annotated text,
  and the code part is highlighted in the file's language by a branch
  of `highlight.rs::units` that takes each block's last span. The
  alternative, structured per-line data on the block and a gutter the
  client draws, changes the document model (a contract) and needs a
  tui story before anything is seen.
* **Dates, not ages (question 4).** The notes want "3 days ago" on
  screen and an absolute timestamp in the document, with tests fixing
  the clock. With the gutter in the text there is no render-time hook,
  and a clock parameter on a command is a test hook in the contract.
  Recommended: the date as `YYYY-MM-DD` from the author time and
  zone, as `git blame` itself shows (the story said committer time;
  git shows the author's), computed by a small pure function in
  `codeless-git` (civil date from epoch seconds; no `time` or `chrono`
  dependency, the stack has neither), so the document is deterministic
  and tests compare text. Relative ages are a later client option.
* **Whole output, then the document (question 5).** "The view fills
  in as blocks arrive" needs stdout streamed from the child
  (`spawn::run` collects it) and a document that grows under a job
  (`commands/search_tree.rs::grow` is the precedent, with
  `spawn_collecting` and `on_progress`). Recommended for this
  milestone: the job collects blame's whole output and the document
  appears when it ends; the filling-in goes to the backlog, to be done
  if blame proves slow in use. Note that `--incremental` prints blocks
  in the order commits are found, not in line order; the parser's
  output is sorted by result line.
* **Security notes** (git's output is shown; git's arguments come
  from the reader):
  * `git` is looked up on `$PATH` only, never in the working directory
    or the project root, as user commands are; a missing program is
    1004 `git.unavailable`. `git -C <dir>` names the directory; the
    child's working directory stays codeless's own.
  * An `id` or a path goes on git's command line. `--end-of-options`
    (git 2.24, 2019) before the id and `--` before every path, and an
    id that starts with `-` is refused as -32602 before git runs:
    otherwise `git.show id=--output=x` writes a file.
  * Read-only: `GIT_OPTIONAL_LOCKS=0` in the environment (so `git
    status` never refreshes the index), `GIT_TERMINAL_PROMPT=0`, no
    pager (`--no-pager`), `--no-color`, `--no-ext-diff` (git's
    configuration may name external diff programs; the reader's
    configuration is the reader's authority, but a diff shown here is
    git's own), `-c core.quotePath=false` so names are readable, and
    `LC_ALL=C` so error messages are matched reliably.
  * Git's output reaches the terminal through the same path as a file:
    the document's text, laid out and sanitised by `codeless-layout`;
    the results document through `flat`. No new path to the terminal.
  * Output bytes are decoded with `TextStore::from_bytes` (lossy
    UTF-8), as files are.
* **Errors.** 1004 `git.unavailable` (`data.reason`: `missing` or
  `not_a_repository`, `data.path`) for a missing program and for a
  path outside a working tree, as the stories say; 1001
  `git.not_tracked` for a file git does not know (a blame of an
  untracked file; the stories did not cover it); 1001
  `git.unknown_commit` for an id git rejects; 1003 `doc.not_a_file` for
  a path that is a directory, standard input or a generated document;
  any other failure 1000 `git.failed` with `data.stderr`. Exit status
  128 with `fatal: not a git repository` or `fatal: bad object` are
  how git says the second and fourth.
* **Document ids.** `git:blame:<absolute path>`, `git:show:<id>`;
  `jump_derived` replaces a document of the same path. The kind lists
  that exclude generated documents (`watch.rs::has_file`,
  `commands/doc.rs` around lines 833 and 906, `search_tree.rs` 326,
  `dir.rs` 729) gain `Blame`; `git.show`'s document is of kind `text`
  in this milestone, so `has_file` also excludes paths that start with
  `git:`. `doc.reload` on either is 1003 `doc.not_a_file`, as on a
  results document; run the command again instead.
* **Waves.** Wave 1: git-crate (new, 1 pt: the crate in the
  workspace, `commands/git.rs` registered with nothing in it, so that
  the next two stories do not both create the same files). Wave 2, in
  parallel worktrees: blame-parser (`codeless-git/src/blame.rs`,
  `date.rs`) and commit-show (`codeless-git/src/call.rs`, `show.rs`;
  `commands/git.rs` gets the runner and the error mapping,
  `commands/git_show.rs` the command). Wave 3: blame-view
  (`commands/git_blame.rs`, `highlight.rs`, the kind lists, the theme
  classes, the tui's one line).
* **Split roles:** commit-show and blame-view put git's output on the
  terminal, so by the guide's sanitising trigger each is done by two
  agents (tests first, the orchestrator checks them red, then the
  implementation). blame-parser and git-crate: none.
* **Contracts.** Four commands, as the namespace table and the
  signatures table have them (`git.blame path?`, `git.show id`). What
  touches a contract is the orchestrator's: the crate table's row
  (question 1), the result column of the three synchronous commands
  (question 2), the document kinds line when `blame` lands (named
  "later" already, so no decision), and the `blame.*` classes in the
  class vocabulary note.
* **Tests** need the `git` program: the CI image (`rust:1`) has it, as
  every development machine does. A fixture repository is built by the
  test (`git init`, commits with `-c user.name -c user.email` and
  `GIT_AUTHOR_DATE`/`GIT_COMMITTER_DATE` fixed, so ids and dates are
  stable), in a helper module `crates/codeless-core/tests/git_support/`
  like `sym_support`; the binary's tests use a sandbox as
  `crates/codeless/tests/sym_index.rs` does.
* **Decided by Andreas on 2026-10-31: every open question below as
  recommended (the default in brackets), P82 in `docs/decisions.md`.**
  The ⚠️ human dependencies (checks on real tools) are not questions
  and stay open.
* **Open questions for Andreas** (recommended defaults in brackets;
  background in each):
  1. **Where git runs.** The crate table (`docs/architecture.md`) says
     `codeless-git` is "running git and parsing its output" and may
     depend on model and text only; pure crates do no I/O and starting
     programs is `codeless-platform`'s (P69). Make `codeless-git` pure
     (parsers, builders, the argument lists as data) and run git in
     `codeless-core`'s `commands/git.rs` through
     `codeless_platform::spawn::run`; the row's wording becomes
     "parsing git's output into `blame` and `diff` documents" [yes].
     Blocks every story.
  2. **Every git command is a job.** The signatures table gives
     `git.show`, `git.status` and `git.diff` a document as result and
     the stories call them synchronous; in the viewer they would hold
     the main loop. All four return a job handle, the document arrives
     when the job ends, `--wait` for scripts, and the signatures table
     says "a job; then a document" for all four [yes]. Blocks
     commit-show, and git 2's changed-files and diff-document.
  3. **The blame document's shape.** A `blame` document is the
     annotated file as text: one `line` block per file line, gutter
     text `<id> <author> <date> │` as classed spans before the line's
     code, code highlighted in the file's language; no change to the
     document model, visible in `view.render` today [yes]. The
     alternative is per-line data on the block and a client-drawn
     gutter, a model change plus a tui story. Blocks blame-parser and
     blame-view.
  4. **Dates in the gutter.** `YYYY-MM-DD` from the author date, as
     `git blame` shows, computed by a pure function and deterministic
     in tests; relative ages ("3 days ago") are a later client option
     [yes]. Blocks blame-parser.
  5. **No filling-in while blame runs.** The job collects all of
     `git blame --incremental` and the document appears when it ends;
     a document that grows as blocks arrive is a backlog item [yes].
     Blocks blame-view.
  6. **What `git.show` shows.** `git show --format=raw` (git's own
     format with `parent` header lines, which give the parents without
     a second call), `--no-color`, as a `text` document [yes]. The
     alternative at no cost: `--color=always` through
     `codeless_source::parse_ansi` (P58), coloured in git's colours
     rather than the theme's. Blocks commit-show.
  Only (1) and (2) touch a contract.
* **Points 13 → 15**: git-crate 1 new, commit-show 3 → 4 (it builds the
  runner and the error mapping every later command uses); blame-parser
  5 and blame-view 5 unchanged. Models: haiku for git-crate, sonnet
  for blame-parser and blame-view, opus for commit-show (the
  subprocess pattern and its safety).

## Stories

* [ ] [The git crate](milestone-1-blame/git-crate.md) — 1 pt
* [ ] [Parsing incremental blame](milestone-1-blame/blame-parser.md) — 5 pts
* [ ] [Blame view](milestone-1-blame/blame-view.md) — 5 pts
* [ ] [Showing a commit](milestone-1-blame/commit-show.md) — 4 pts

Total: 15 pts
