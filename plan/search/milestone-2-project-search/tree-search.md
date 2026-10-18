# Searching a tree

As a script author
I want to search a directory tree as a cancellable job
so that I can find matches across a large project without blocking.

## Refinement

* `search.tree pattern=... mode= case= word=` (options from the
  `matcher` story) starts a job and returns `{job, state: "running"}`
  at once, per `docs/command-api.md`'s Jobs section.
* The walk runs on the worker pool (`docs/architecture.md` process
  model); the main loop is never blocked.
* Progress streams as `search.progressed` events (new matches as they
  are found); `search.finished` fires when the walk completes, is
  capped, or is cancelled.
* Uses `grep`, `grep-searcher`, `grep-regex` and `ignore` as libraries
  (Unlicense OR MIT), never a subprocess call to `rg`
  (`docs/research/code-intelligence.md` section 7,
  `docs/architecture.md` stack table).
* `job.cancel job=ID` stops the walk promptly; the job's final state
  is `"cancelled"`.
* As soon as the job starts, its `results` document (see
  `results-document`) becomes the session's current document, and the
  command handler pushes a history entry for the location the search
  was started from — the same way any navigation does. Going back with
  `nav.back` therefore returns to where the search was started, not
  into the middle of the results as they fill in. The document is
  current from the first `search.tree` call, before any match has
  arrived; it fills in as `search.progressed` events land.
* `codeless run`/`codeless ctl --wait` waits for `search.finished` and
  prints the final result, per `docs/command-api.md`.
* This story is the job lifecycle only: scope selection (`scopes`) and
  the results document shape (`results-document`) are separate
  stories.

## Adjusted (2026-10-15, against the code)

* **What exists and is reused.**
  * The walker: `codeless_fs::walk_while` (`crates/codeless-fs/src/walk.rs`,
    built by code 2): the `ignore` crate's `WalkBuilder`, `.gitignore`
    and `.ignore` on and dotfiles off by default (`WalkOptions`),
    `.git` never entered, one path at a time, in name order, with a
    `keep_going` the caller answers at every entry, so a cancelled walk
    stops at the next entry. Binary files are already left out by
    `codeless_fs::classify` (extension first, then a NUL in the first
    8 KiB).
  * The matcher: `codeless_search::matching_lines(&TextStore, &Query)`
    (search 1) gives the matched lines of a text with their `Range`s,
    for `mode`, `case` and `word` exactly as `search.start` and
    `search.filter_lines` read them (`commands/text.rs::query`,
    `ModeParam`, `CaseParam`, `invalid_pattern`).
  * Jobs: `crates/codeless-core/src/jobs/mod.rs`. A worker gets a
    `Worker` with `is_cancelled()` and `progress(value)`, which
    publishes `<namespace>.progressed` as `{job, progress}`; the loop
    collects outcomes on `Event::JobFinished` and publishes
    `job.finished` then `search.finished`, both carrying the job's
    `Status` (`job`, `command`, `state`, `result?`, `error?`).
    `job.cancel` marks the job `cancelled` at once and publishes the
    finished events itself. `Jobs::when_done` runs a hook on the main
    thread when a `done` job is collected. `jobs::register` gives a
    handler only the `Jobs` slot; a handler that also needs the
    session uses `register_with_context` with `Context<'_, Open>` and
    `other_state::<Jobs>()`, as `sym.index` does
    (`commands/sym.rs::start_index`), which also cancels the job it
    replaces.
  * `--wait` exists on `codeless run` and `codeless ctl`
    (`crates/codeless/src/main.rs`, `ctl.rs`; `Session::wait_job`).
    `xtask scripts` prints a PENDING notice naming this story
    (`xtask/src/scripts.rs`): the script removes it.
  * The `results` document: `commands/search.rs::results_document(id,
    &[Entry])`, `Entry { text, target }`, `flat` (sanitising), and
    `Open::jump_derived`, which makes it current as a jump with a
    history entry, replacing a document with the same id. The ids in
    use are `results:filter_lines:<path>`, `results:sym.definition:<name>`,
    `results:sym.references:<name>`, `results:nav.follow:<name>`.
* **What the story got wrong or left open.**
  * No `grep-*` crate is needed (track README, "ripgrep as a
    library"): `ignore` 0.4.33 (codeless-fs) and `regex` 1.13
    (codeless-search) are in the tree already; `grep-searcher`,
    `grep-regex` and `grep` are not. Reusing `matching_lines` keeps one
    matcher and one smart-case rule for every search command; binary
    detection is `classify`'s, so `scope=text` agrees with `fs.classify`.
    The stack table ("`regex`, `grep-*`, `ignore`") allows this;
    `THIRD-PARTY.md` is unchanged. Recommended default: no `grep-*`
    (question 1 below).
  * The job states are `running`, `done`, `error`, `cancelled`
    (`jobs::State`); there is no `"finished"` state. A search with no
    match ends `done` with an empty result.
  * `search.finished` carries the `Status`: a `capped` flag or counts
    live inside `result`, not beside `state`.
  * Progress runs on the worker thread today. For the results document
    to grow on the main thread *before* a client sees
    `search.progressed` (results-document's third criterion), progress
    must be collected like completion: `Worker::progress` sends down
    the completions channel, `Jobs::collect`, `apply` and `wait` run an
    `on_progress` hook (`Jobs::on_progress(number, hook)`, beside
    `when_done`) and then publish the event; the waker is called for
    progress too, so the loop turns. This story makes that change,
    since it owns the lifecycle; results-document only uses it. It is
    `jobs/mod.rs`, not the main loop: no split roles. Progress not
    hooked behaves as today.
  * The handler, in a new file `crates/codeless-core/src/commands/search_tree.rs`
    (so scopes, results-document and search-history edit different
    files): checks `pattern` (`-32602 search.invalid_pattern`, no job
    started), `path` (default: the project root of the current
    document, else of the working directory, as `sym.rs::default_root`;
    missing is 1001 `search.root_not_found`, not a directory 1003
    `search.not_a_directory`, as `sym.index` answers), cancels a
    running `search.tree` job, makes the empty results document
    `results:search.tree` current with `jump_derived` (so history is
    pushed at start), then spawns. One id per session, replaced by the
    next search, as `search.filter_lines` replaces its document
    (question 2).
  * `scope` defaults to `subtree` and `path` to the root, so
    `search.tree pattern='fn main' path=crates` is valid; the other
    scopes are the scopes story. The job's result (what `--wait`
    prints): `document` (the id), `files` (`[{path, matches}]`, paths
    relative to the root, walk order), `matches`, `searched` (files
    read). `progress` of `search.progressed`: `{files, matches, batch:
    [{path, line, col, text}]}`, the batch being the matches found
    since the last event, at most every 50 ms or 200 matches; the walk
    itself is `codeless_search::tree::search(root, options, query,
    sink)` in a new module `crates/codeless-search/src/tree.rs`,
    reading each file with `std::fs::read` into `TextStore::from_bytes`
    (the crate may depend on `codeless-fs`: dependency table; the
    "Pure: no I/O" line of its `lib.rs` is narrowed to `find`).
  * `codeless run search.tree ... --wait` (no loop) works through
    `Jobs::wait`, which applies progress and completion in the calling
    thread. The example script and the black-box test use a throwaway
    project (two files holding `fn main`, a `.git`), not this
    repository's `crates/`, so the expected output is fixed.
  * `session.info` reports the session, not the document; the criterion
    uses `doc.info`. With no document open before the search there is
    nothing to go back to: `nav.back` is 1002 and the results document
    is simply current.
* **Files touched:** `crates/codeless-search/src/tree.rs` (new),
  `crates/codeless-search/src/lib.rs`, `crates/codeless-search/Cargo.toml`
  (`codeless-fs`), `crates/codeless-core/src/commands/search_tree.rs`
  (new), `commands/mod.rs` (registration), `crates/codeless-core/src/jobs/mod.rs`
  (progress hook), tests under `crates/codeless-core/tests/` and
  `crates/codeless/tests/`, `examples/scripts/search-tree.sh` and
  `.expected`, `xtask/src/scripts.rs` (PENDING removed),
  `docs/command-api.md`'s generated reference.
* **Split roles:** none (the jobs table is not the main loop; no
  sanitising or source mapping is changed).
* **Points 5 → 6**: the progress hook in the jobs framework and the
  results document current at start are new to the story.
* **Model:** opus (threads, the jobs framework, the loop's ordering).

## As built (2026-10-18)

* **Library.** `codeless_search::tree::search(root, options, &Matcher,
  keep_going, found)` walks with `codeless_fs::walk_while`, reads each
  file with `std::fs::read` into `TextStore::from_bytes` and hands each
  file with matching lines to `found`; it returns `Searched { files }`,
  the files read. It takes a compiled `Matcher` rather than a `Query`:
  `Matcher::new(&Query)` (new in `lib.rs`) compiles the pattern once,
  so the handler checks the pattern on the main thread and the worker
  does not compile it again per file; `find` and `matching_lines` now
  delegate to it.
* **Jobs.** Collected progress is chosen when the job starts,
  `Jobs::spawn_collecting`, beside `spawn`: deciding it in
  `on_progress`, after the worker has started, would race with the
  worker's first progress. `Jobs::on_progress(number, hook)` takes an
  `FnMut(&Value) + Send` run with each collected progress on the main
  thread before it is published; progress of a job no longer running is
  dropped; jobs started with `spawn` publish from the worker as before.
  No command leaves a progress hook yet (results-document will), so
  `on_progress` carries an `expect(dead_code)` outside tests; its
  criterion is proved by unit tests in `jobs/mod.rs`, since `Jobs` is
  crate-private.
* **Handler.** `commands/search_tree.rs`, registered in
  `commands/mod.rs`; a `Running` slot remembers the job a new search
  cancels. `scope` accepts `subtree` only. `matches` counts matching
  lines (one per line, as the results lists have one entry per line);
  a batch entry's `col` is that of the line's first match, 1 when the
  match began on an earlier line, and its `text` is `flat`. Paths are
  relative to the project root of `path` (or `path` itself when it is
  outside that root), `/`-separated. `default_root` in `sym.rs` became
  `pub(super)`.
* **No generated reference exists in `docs/command-api.md`**: the
  reference is `rpc.discover`/`help`, which list `search.tree` from its
  registration. The command lists in `tests/commands.rs`,
  `tests/discover.rs` and `codeless/tests/run.rs` gained `search.tree`;
  `xtask/tests/checks.rs` now checks that no pending notice is printed.

## Acceptance criteria

- [ ] `examples/scripts/search-tree.sh` (with `search-tree.expected`)
      runs `search.tree` with `codeless ctl --wait` against a headless
      server on a throwaway project and checks the final result
      (`files`, `matches`), not a bare handle; `xtask scripts` no
      longer prints its PENDING notice (moved here from core 2,
      script-examples: the first shipped job).
- [ ] `search.tree pattern='fn main' path=crates` returns a job handle
      (`{job, state: "running"}`) at once; `wait_job` on it then gives
      the final result with `document`, `files`, `matches` and
      `searched`.
- [ ] At least one `search.progressed` event (`job`, `progress.batch`
      non-empty) arrives before `search.finished`, in that order on one
      bus subscription; a hook left with `Jobs::on_progress` has run on
      the main thread before the subscriber sees the event (in-process
      test with `set_job_waker`, as `tests/jobs.rs`, no sleeps).
- [ ] `job.cancel` on a running `search.tree` job: `job.status` reports
      `cancelled`, `search.finished` carries `state: "cancelled"`, and
      waiting on it is 1005.
- [ ] `codeless ctl search.tree pattern='fn main' scope=subtree
      path=crates --wait` (black box, over the socket, in a throwaway
      project whose `crates/` holds two files with `fn main` and one
      without) prints a result where `.files | length` is 2, each
      `path` relative to the root.
- [ ] A pattern with no matches ends with `state: "done"`,
      `files: []` and `matches: 0`, not an error.
- [ ] Immediately after `search.tree pattern='fn main' path=crates`
      returns its job handle, `doc.info` reports the current document
      as `results:search.tree`, kind `results`, before `search.finished`
      arrives; `nav.back` afterwards returns to the document and
      position the search was started from.
- [ ] `search.tree pattern='(' mode=regex` is `-32602
      search.invalid_pattern` and `job.list` shows no new job; a `path`
      that does not exist is 1001, a file is 1003.

## Execution notes

* **Crates:** codeless-search (the tree module), codeless-fs (walking),
  codeless-core (the handler, the jobs framework's progress hook)
* **Commands:** `search.tree` (new); events `search.progressed`,
  `search.finished` (new)
* **Depends on:** search/milestone-1
* **Model:** opus
