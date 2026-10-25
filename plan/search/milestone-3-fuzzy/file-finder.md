# Finding files

As a keyboard user
I want to find a file by typing a few characters of its name
so that I can jump to it without navigating the directory tree.

## Refinement

* `search.files pattern=arch` — new, owned by this track — runs
  incrementally over the walked file list, scored by `fuzzy-matcher`.
* "Incrementally" means retyping a character does not re-walk the
  tree: the first call for a given scope walks and caches the file
  list; later calls with a changed `pattern` but the same scope reuse
  the cached list, mirroring `search.update`'s pattern from
  milestone 1 but scoped to file names, not document content.
* Scope parameters reuse the `scopes` story's set (`subtree`, `types`,
  `text`, `visited`); the default scope is `text`, the same default
  walked list as project search.
* Results: a ranked list of `{path, score, positions}`, capped with a
  notice when the candidate count exceeds the cap (reusing milestone
  2's default).
* Out of scope: reacting to file-system change events to refresh the
  cache; a caller re-issues `search.files` to refresh it.

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.**
  * The walk: `codeless_fs::walk_while(root, WalkOptions::default(),
    keep_going)` lists the text files one at a time, in path order,
    the ignore rules on and dotfiles off, and asks `keep_going` at
    every entry (search 2 reuses it the same way).
  * The root: `commands/search_tree.rs::search_root` (a `path`,
    canonical; 1001 `search.root_not_found`, 1003
    `search.not_a_directory`) and `root_without_path` (the project
    root of the current document, else of the working directory, and
    from the results document of a project search the project it
    searched), with `base_of` and `relative` for paths relative to the
    project root, `/`-separated. They become `pub(super)`.
  * Jobs: `Jobs::spawn_collecting`, `Worker::progress`,
    `Worker::is_cancelled`, `Jobs::cancel`, `Jobs::has_loop` (false in
    `codeless run`, where no loop would ever collect a job), and
    `register_with_context` with `Context<'_, Open>` and
    `other_state::<Jobs>()`, all as `search_tree.rs` uses them. A hook
    left with `Jobs::on_progress` runs on the main thread before the
    event is published; it can push into an `Arc<Mutex<..>>` the
    handler's slot shares, as `Growth.queue` does.
  * `--wait` on `codeless run` and `codeless ctl` waits for the job a
    result names (`jobs::handle_job` reads `job` and `state`) and
    prints the job's final result.
  * The matcher: `codeless_search::fuzzy::fuzzy_match` (fuzzy-matcher).
* **What the story got wrong or left open.**
  * The scopes are dropped (milestone question 3): the signature row
    names `scope=text` only, `types` adds nothing a fuzzy finder
    wants, and the visited list is nav 5's. `path?` names the
    directory walked, as for `search.tree`; omitted, the root is
    `root_without_path`'s.
  * A walk cannot run in the main loop, so the first call is a job
    (question 3). The shape: `search.files pattern= path?
    refresh=false limit=100` answers at once from the list cached for
    the root: `matches[] {path, score, positions}` (the first `limit`
    by score, ties in walk order; the empty pattern lists the first
    `limit` files in walk order with no positions), `root` (absolute,
    what `path`s are relative to), `files` (how many the list holds so
    far), `complete` (the walk is done), `capped`. When no list is
    cached for the root, or `refresh` is true, or `path` names another
    root, the handler drops the cache, cancels a walk still running,
    and starts a job `search.files` with `spawn_collecting`; the
    worker sends batches of paths as progress (`{files, batch:
    [paths]}`, at most every 50 ms or 500 paths), the hook appends them
    to the shared list, and the job's result is the answer for the
    `pattern` and `limit` of the call that started it, complete. While
    it runs, every answer carries `job` and `state: "running"` too, so
    `--wait` works on any of them and a client knows what to listen
    for. In a session with no loop (`has_loop` false) the handler
    walks in the calling thread and answers complete, as `sym.outline
    path=` extracts in the calling thread for `codeless run` (P50).
  * The cap: the list stops at 100 000 paths (`FILE_CAP`), `capped` is
    true, no notice line (there is no document); `limit` is at least 1
    (-32602 otherwise). Milestone question 4.
  * The cache lives for the session (one root at a time, the last
    asked); nothing watches the tree. `refresh=true` is how a caller
    gets a fresh list; the file finder of tui 7 passes it when its
    prompt opens.
  * Paths that are not UTF-8 are `to_string_lossy`, as in
    `search.tree`.
* **Files touched:** `crates/codeless-core/src/commands/search_files.rs`
  (new: the slot with the cached list, the job, the handler),
  `commands/search_tree.rs` (visibility of `search_root`,
  `root_without_path`, `base_of`, `relative`), `commands/mod.rs`, the
  command lists in `crates/codeless-core/tests/commands.rs`,
  `tests/discover.rs` and `crates/codeless/tests/run.rs`, tests
  `crates/codeless-core/tests/search_files.rs` (a throwaway tree as
  `search_scopes.rs` makes one) and a `codeless ctl --wait` test under
  `crates/codeless/tests/`.
* **Split roles:** none (the jobs table is not the main loop; nothing
  is sanitised here: paths go out as JSON).
* **Points 5 → 6**: the job, the two shapes of answer and the no-loop
  path are new to the story.
* **Model:** opus (threads, the jobs framework, a result that is also a
  handle).

## Acceptance criteria

- [x] In a session with a loop, the first `search.files pattern=arch`
      on a throwaway project (`docs/architecture.md`,
      `docs/command-api.md`, `src/main.rs`, a `.gitignore`d file and a
      dotfile whose names would match) returns at once with `complete:
      false`, `job` and `state: "running"`; `job.wait` on it gives
      `matches` with `docs/architecture.md` first, `complete: true`,
      `files: 3`, and `root`; the ignored file and the dotfile are not
      listed.
- [x] A second call with another `pattern` after the walk is done
      answers from the cache: no new job in `job.list`, `complete:
      true` at once; `refresh=true` starts a new job; a different
      `path` starts a new job and drops the old list.
- [x] Each match's `positions`, read back from its `path` as character
      indices, spell out the pattern in order; the empty pattern lists
      the files in walk order with no positions; `limit=1` gives one
      match and `limit=0` is -32602.
- [x] `search.files pattern=arch path=docs` lists only files under
      `docs/`, their `path`s relative to the project root; a `path`
      that does not exist is 1001 `search.root_not_found`, a file 1003
      `search.not_a_directory`.
- [x] `codeless ctl search.files pattern=arch --wait` against a
      headless server on the throwaway project prints the final result
      with `.matches[0].path` equal to `docs/architecture.md` (the
      milestone demo); `codeless run search.files pattern=arch` (no
      loop) prints the same list, complete, with no `job`.
- [x] With `FILE_CAP` reached (a test constructor or a `cfg(test)`
      cap, not a tree of 100 000 files), `capped` is true, `files` is
      the cap, and the walk stopped (no file past the cap is listed).
- [x] At least one `search.progressed` of the job (`progress.batch`
      non-empty, `progress.files`) is published before
      `search.finished`, both with the job's id, on one bus
      subscription.

## Execution notes

* **Crates:** codeless-search (the matcher), codeless-fs (the walk),
  codeless-core (the handler, the cache, the job)
* **Commands:** `search.files` (new); events `search.progressed`,
  `search.finished` (of its job)
* **Depends on:** fuzzy-matcher, search/milestone-2
* **Model:** opus

## As built

* `crates/codeless-core/src/commands/search_files.rs`: the slot
  `Cache` (the root walked, the base, the list behind an
  `Arc<Mutex<Listing>>`, the walk's job), `list_files` (over
  `codeless_fs::walk_while`, stopping at the first path beyond the
  cap), the worker's `walk` with a `Batch` that reports at most every
  50 ms (checked at every walk entry) or 500 paths, and the handler.
  The hook left with `Jobs::on_progress` appends each batch; the hook
  left with `Jobs::when_done` sets `complete` and `capped`, so a job
  cancelled with `job.cancel` leaves an incomplete list that the next
  call walks again. `FILE_CAP` is 100 000; the cap criterion is proved
  by unit tests of `list_files` with a cap of 3.
* `commands/search_tree.rs`: `search_root`, `base_of` and `relative`
  are `pub(super)`. `root_without_path` stays private: without `path`
  the handler uses `current_project`, which already was `pub(super)`
  and is `root_without_path` with the root of the last project
  search.
* The empty pattern answers `score: 0` and `positions: []` (the
  matcher's answer), not a missing field.
* Tests: `crates/codeless-core/tests/search_files.rs` (12, a
  session with a loop through a job waker; no sleeps) and
  `crates/codeless/tests/search_files.rs` (`ctl --wait` against a
  headless server, and `codeless run`).
* **Found:** answering is the matcher over the whole list on the main
  thread. Over 100 000 paths of about 50 characters, `fuzzy_match`
  takes about 75 ms for `x`, 260 ms for `arch` (nothing matches)
  and 450 ms for `cmdfile` (all match), in release. That is well over a
  frame at the cap; at 10 000 paths it is a tenth of that. A follow-up
  (a quick subsequence check before the scoring, or scoring in a job)
  is for the orchestrator to plan.
