# Milestone 4 — Agent follow

Goal: watch what an agent changes, as it changes it. A reviewer of
agent-written code should be able to sit back and watch a long agent
run unfold in codeless, without manually reopening each file the agent
touches.

Phase: 5
Depends on: ext/milestone-1, markdown/milestone-5

Demo:

```
$ codeless ctl user.follow state=start
```

Start an agent in one pane and codeless, run as above, in follow mode
in another pane; each file the agent writes appears in codeless at the
changed place; pressing any key pauses following.

## Design notes (apply to all stories)

* The change feed watches the project root, respecting ignore rules,
  by reusing codeless-fs's existing watcher — this milestone does not
  add a second one.
* Follow mode jumps are history entries, so the reader can go back with
  `nav.back` like any other move.
* Any input from the reader pauses following. It resumes on command.
* Bursts of changes are debounced, and the latest wins.

## Adjusted (2026-10-28, against the code)

Each story carries its own section. What applies to the milestone:

* **Where the milestone stands.** Markdown 5's watcher is built, and
  it is not the one the design note assumes. `codeless_fs::Watcher`
  (`crates/codeless-fs/src/watch.rs`) watches the parent directory of
  each *file* it is given, non-recursively, filters the events by
  name, collects them for a `DEBOUNCE` window of 100 ms (`coalesce`,
  property-tested) and reports the distinct paths, no kinds (only
  `Access` events are dropped). Core's `Watch` slot
  (`crates/codeless-core/src/watch.rs`) keeps the watched set equal
  to the open file documents after every command (`Session::sync_watch`),
  and `Runtime::new` (`runtime.rs`) turns each report into an
  `Event::Command doc.reload`. Nothing watches a tree, and nothing
  applies ignore rules to a watch; the ignore rules live in the walk
  (`crates/codeless-fs/src/walk.rs`, the `ignore` crate's
  `WalkBuilder` with `standard_filters`). So "reusing the existing
  watcher" means adding a tree mode to the same module, on the same
  `notify` backend, not using it as it is. That is its own story now,
  tree-watcher, split out of change-feed.
* **What else is reused.** A `results` document is built by
  `commands/search.rs::results_document(id, entries)` (one line per
  entry, a link to its target) and opened as a jump by
  `Open::jump_derived` or refreshed in place by
  `Open::replace_derived` (`commands/open.rs`), as `search.tree` and
  `sym.references` do; `user.changes` is `results:user.changes`.
  Publishing from a thread exists (`Worker::progress` publishes
  `<ns>.progressed` from a worker, `jobs/mod.rs`); in-process
  consumers drained on the main thread are ext 1's hooks runner
  (`Bus::subscribe_in_process`, drained in `Session::dispatch`,
  `feed_key`, `key_timeout`, `collect_jobs`, `wait_job`), and follow
  mode joins that drain. `nav.goto path= line=` (`commands/nav.rs`)
  opens the file if needed and records a history entry; `nav.back`
  walks back. `codeless ctl` finds the session by `--socket`,
  `--session`, `CODELESS_SOCKET`, else the only one running
  (`crates/codeless/src/ctl.rs`), which is what an agent's hook,
  not a child of codeless, relies on.
* **The design notes, corrected.**
  * "Reusing codeless-fs's existing watcher": see above; a tree mode
    is added to it. The feed starts on demand, not with the session
    (question 1): a tree watch costs one inotify watch per directory
    not ignored, and nav 5's watch tests already ran out of inotify
    instances on this machine.
  * "Bursts are debounced": the watcher's window, 100 ms, no option
    (question 3).
  * "Any input pauses following": done in core's `Session::feed_key`
    (question 4), so no tui story is needed.
  * "Each file appears at the changed place": a watcher knows paths,
    not lines. Question 2 gives the first differing line for an open
    document and the start of the file otherwise; the hook recipe
    gives exact lines.
  * `nav.goto` has no "outside the project root" refusal
    (`resolve_path` resolves, `load` opens any readable file; a
    binary file is 1003 `fs.binary_file` from `nav.follow`'s path,
    not `nav.goto`'s). The recipe's criterion that relied on it is
    corrected.
* **Waves.** Wave 1, two parallel worktrees: tree-watcher
  (`crates/codeless-fs/src/watch.rs`, its tests) and
  agent-hook-recipe (`scripts/recipes/`, `docs/configuration.md`, a
  test under `crates/codeless/tests/`); change-feed can start in a
  third against the watcher's API as its section fixes it
  (`crates/codeless-core/src/commands/changes.rs`), rebasing when
  tree-watcher merges. Wave 2: follow-mode (`commands/follow.rs`,
  `session.rs` for the key pause).
* **Split roles:** none by the guide's triggers (`session.rs`'s
  `feed_key` is not the main loop; `runtime.rs` is not edited).
  Paths from the watcher are file names from the filesystem and are
  shown through `results_document`'s `flat` (control characters
  replaced, bidi controls sanitised) as search results are; they
  never reach a command line. The recipe runs `codeless ctl` with the
  agent's path as a parameter value, not through a shell
  interpolation, and the documentation shows it quoted.
* **⚠️ Human dependency.** Claude Code's hook payload (a `PostToolUse`
  hook on `Edit`, `Write` and `MultiEdit`; JSON on stdin with
  `tool_input.file_path`) is what the recipe assumes; Andreas checks
  the recipe on his own Claude Code and the documentation says what
  was found. The recipe needs `jq`.
* **Contracts.** `user.changes` and `user.follow` are `user.*`
  commands codeless ships (ext 2, question 1); the event
  `user.changed` is new and named by the contract's rule (past
  tense, the command's namespace); the catalogue of events in
  `command-api.md` gains it: the orchestrator's one line. The option
  `changes.limit` is `docs/configuration.md` matter.
* **Decided by Andreas on 2026-10-31: every open question below as
  recommended (the default in brackets), P82 in `docs/decisions.md`.**
  The ⚠️ human dependencies (checks on real tools) are not questions
  and stay open.
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) *The feed starts on demand.* `user.changes state=start` (or
  `user.follow state=start`, which starts it) watches the project
  root; nothing is watched that the reader did not ask for, and a
  viewer that never follows costs no inotify watches (story
  change-feed) [yes]. Blocks change-feed.
  (2) *The changed place.* A watcher knows that a file changed, not
  where. Proposal: for a document that is open, the first line whose
  text differs between the open revision and the file on disk, found
  when the change is handled and before the reload; for a file not
  open, line 1; `user.changed` carries `line` when known, and follow
  mode's `nav.goto` uses it, so the second change to a followed file
  lands on the changed line (stories change-feed, follow-mode)
  [yes]. Blocks change-feed and follow-mode.
  (3) *The debounce and the cap.* The watcher's fixed 100 ms window
  (`codeless_fs::watch::DEBOUNCE`), no option, as reload has none;
  the cap on kept entries is the option `changes.limit`, default 200
  (story change-feed) [yes]. Blocks change-feed.
  (4) *Pause on any key in core.* `Session::feed_key` pauses follow
  mode before the key is handled, so any key typed pauses, with no
  tui change and no key context; commands over the socket do not
  pause (story follow-mode) [yes]. Blocks follow-mode.
  (5) *How the recipe ships.* A file in the repository
  (`scripts/recipes/follow-claude-code.sh`), shown in full in the
  documentation and run by the test suite; not installed, since
  nothing installs scripts (story agent-hook-recipe) [yes]. Blocks
  agent-hook-recipe.
* **Points:** 13, unchanged in total: change-feed 5 → tree-watcher 3
  + change-feed 4, follow-mode 5 → 4, agent-hook-recipe 3 → 2.
  Models: sonnet for all four.

## Stories

* [ ] [Tree watcher](milestone-4-agent-follow/tree-watcher.md) — 3 pts
* [ ] [Change feed](milestone-4-agent-follow/change-feed.md) — 4 pts
* [ ] [Follow mode](milestone-4-agent-follow/follow-mode.md) — 4 pts
* [ ] [Recipe: an agent hook that drives codeless](milestone-4-agent-follow/agent-hook-recipe.md) — 2 pts

Total: 13 pts
