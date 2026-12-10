# Milestone 4 — Agent follow: notes

Working notes of [the milestone](../milestone-4-agent-follow.md): adjustment
reports against the code, review findings and milestone-end results,
moved here on 2026-11-08 so that the milestone file stays an index.
Each story file carries its own adjustments.

## Re-checked 2026-11-15 (against the code, before the first dispatch)

* **Decided by Andreas on 2026-11-15: every question of this re-check as
  recommended (P86 in `docs/decisions.md`).**

Each story carries a section of this date, with corrected criteria.
Andreas's decisions of 2026-10-31 (P82 in `docs/decisions.md`) stand.
Where this section and the one of 2026-10-28 below differ, this one
holds.

* **What moved under the milestone since 2026-10-28.**
  * Core's file watcher (`crates/codeless-core/src/watch.rs`) is now
    behind a trait and a factory, is started again after a failure
    and keeps a reason per file (release 2, 2026-10-31). The tree
    watcher is therefore a type of its own in `codeless-fs`
    (`TreeWatcher`), not a mode of `Watcher`, and reload's watcher
    is left alone.
  * A reload finds every location again by its text, a whole line
    (markdown 5, release 2). A follow jump made before the reload
    would be moved by it, and the order of the two watchers' reports
    is not fixed. So the line comes from the reload (`doc.reload`
    and `doc.reloaded` gain `line`), and the feed publishes a change
    to an open document after its reload.
  * ext 2 made the shipped `user.*` commands a list (`SHIPPED` in
    `commands/user.rs`) that a declaration can replace; both new
    commands join it.
  * `keys.feed` does not pass `Session::feed_key`; the pause on a
    key goes into `commands/keys.rs`, which both pass.
  * Found by reading, not changed by anyone: starting a tree watch
    walks the tree, which a command may not do on the main loop; and
    `notify`'s kqueue backend, the one the macOS build uses, cannot
    watch a tree by its directories.
  * Not involved: the private-file helper (the feed keeps no file)
    and the cursor's reported line (the stories assert the session's
    location, not a view's).
* **Points: 17 (13 before 2026-11-15).** tree-watcher 5 (3),
  change-feed 6 (4), follow-mode 4, agent-hook-recipe 2. No story is
  over 8, so none is split. follow-mode is 5 if question 8 is
  answered yes.
* **Dispatch order**, at most two at a time:
  1. **tree-watcher** (opus) beside **agent-hook-recipe** (sonnet).
     File sets: `crates/codeless-fs/src/tree_watch.rs` (new),
     `src/lib.rs`, `src/watch.rs` (two visibilities),
     `tests/tree_watch.rs`; and
     `scripts/recipes/follow-claude-code.sh` (new),
     `docs/configuration.md` (opens "Following an agent"),
     `.gitlab-ci.yml`, `crates/codeless/tests/follow_recipe.rs`.
     Nothing shared. When the recipe has merged, change-feed's
     first agent (the tests) may take the free place beside
     tree-watcher: its tests go through core's seam and need
     nothing of `codeless-fs`.
  2. **change-feed**, split roles: the tests (opus), then the
     implementation (sonnet), after tree-watcher has merged. File
     set: `crates/codeless-core/src/commands/changes.rs` (new),
     `commands/mod.rs`, `commands/user.rs`, `commands/doc.rs`,
     `watch.rs`, `jobs/mod.rs`, `session.rs`, `lib.rs`,
     `crates/codeless-nav/src/`, `crates/codeless-config/src/lib.rs`,
     tests in `codeless-core` and `codeless`, `docs/configuration.md`.
     Alone: it shares `commands/mod.rs`, `commands/user.rs` and the
     documentation section with follow-mode.
  3. **follow-mode** (sonnet), after change-feed has merged. File
     set: `commands/follow.rs` (new), `commands/mod.rs`,
     `commands/user.rs`, `commands/keys.rs`, tests,
     `docs/configuration.md`; `crates/codeless-tui/src/mouse.rs` if
     question 8 is yes.
* **Split roles:** change-feed only (its section says why and which
  tests the first agent writes). tree-watcher is a library with no
  loop; follow-mode edits neither `runtime.rs` nor `session.rs`.
* **Tests and this machine.** Only tree-watcher, and two tests each
  of change-feed and follow-mode, use a real watcher; the rest push
  changes through the seam. One watcher per test and small trees
  (the limits here are 1024 instances and 524288 watches).
* **Contract rows the orchestrator writes.**
  * Before change-feed is dispatched, in `docs/command-api.md`:
    * Names: the shipped `user.*` commands become `user.open_editor`,
      `user.open_with`, `user.changes`, `user.follow`.
    * Events: `user.changed` joins the event names.
  * Before change-feed, in `docs/command-signatures.md`, layer 2:
    * The `doc.reload` row: the result gains `line?`, the first line
      that differs from the revision before, absent when none does
      and for standard input; it publishes `doc.reloaded` (`path`,
      `revision`, `stage?`, `line?`). Source: ext 4, change-feed.
    * A row `user.changes`: parameters `state?` (`start`, `stop`;
      left out: list). Result `watching`, `scanning` (true until the
      tree has been walked), `unwatched?` (why part of the tree is
      not watched), `entries[]`, newest first, each `path`, `kind`
      (`created`, `modified`, `removed`) and `line?`, at most the
      option `changes.limit` (default 200). `start` watches the
      project root of the current document, else of the working
      directory, under the ignore rules, and returns at once.
      Without `state` it also makes `results:user.changes` current:
      a jump the first time, refreshed in place while it is current.
      Each change is published as `user.changed` (`path`, `kind`,
      `line?`): line 1 for a file that is not open; for an open
      document after its `doc.reloaded`, with that line; no line for
      `removed`. 1004 `changes.unwatchable` when the root cannot be
      watched or the system's watcher cannot watch a tree. A
      declaration named `changes` replaces it. Source: ext 4,
      change-feed.
  * Before follow-mode, in `docs/command-signatures.md`, layer 2:
    * A row `user.follow`: parameters `state?` (`start`, `stop`,
      `pause`, `resume`; left out: report). Result `following`,
      `paused`. `start` starts the feed if it is not running (its
      1004 passes through); from then on each batch of changes is
      one jump, as `nav.goto` makes it, to the last change that is
      not `removed`. A key the reader types pauses, `keys.feed`
      included; a command over the socket does not. `stop` leaves
      the feed running. 1002 `follow.not_following` for `pause` or
      `resume` without `start`. A declaration named `follow`
      replaces it. Source: ext 4, follow-mode.
  * No row for tree-watcher or the recipe, and none in
    `docs/architecture.md`: `codeless-core` already depends on
    `codeless-fs` and `codeless-nav`, and `codeless-fs` on `notify`
    and `ignore`.
  * The option `changes.limit` and the section "Following an agent"
    are `docs/configuration.md` matter, written by the stories.
* **New questions for Andreas** (recommended defaults in brackets;
  numbered on from the five of 2026-10-28):
  (6) *A tree that can only partly be watched.* Starting the feed
  returns as soon as the project root is watched, and the rest is
  walked in the background. If a directory further down cannot be
  watched (the system's watch limit), should the feed fail, or go on
  with what it has? Proposal: go on, and say why in the result
  (`unwatched`), as `doc.info` does for a file that cannot be
  watched; only a root that cannot be watched is the error 1004
  [go on and say so]. Blocks tree-watcher and change-feed.
  (7) *macOS.* The build has no C, so on macOS `notify` uses kqueue,
  which sees a write to a file only if that file is itself watched:
  one open descriptor per file in the project, against a usual
  limit of 256. Proposal: on such a system `user.changes
  state=start` and `user.follow state=start` are 1004
  `changes.unwatchable` with a message that says so, the
  documentation points to the hook recipe, which works everywhere,
  and FSEvents (which links a system framework) is a later decision
  if a macOS reader asks [refuse, and point to the recipe]. Blocks
  tree-watcher.
  (8) *Does the mouse pause following?* The decision of 2026-10-31
  (question 4) pauses on any key. A wheel tick or a click is not a
  key. A reader who scrolls with the wheel to read something would
  be pulled away by the next change. Proposal: a mouse gesture that
  did something pauses too; the viewer dispatches `user.follow
  state=pause` for it, one more point on follow-mode [yes]. Blocks
  follow-mode only.
  (9) *No sign of following on screen.* Nothing in the viewer says
  that following is on, or that a key has just paused it; the
  reader asks with `user.follow`. Proposal: leave it so in this
  milestone and judge it at the demo; a word in the status line
  would be a small tui story afterwards [no sign now]. Blocks
  nothing.
  The addition of `line` to `doc.reload` and `doc.reloaded` is a
  contract change that question 2 of 2026-10-31 implies (the changed
  line of an open document); it is listed above for the orchestrator
  and is no new question.
* **⚠️ Human dependencies (checks, not questions).**
  * *Claude Code's hook payload* (Andreas, on his own Claude Code).
    Blocks the merge of agent-hook-recipe, not its dispatch. To look
    at, in the JSON a `PostToolUse` hook gets on stdin: that
    `tool_input.file_path` is there for `Edit` and `Write`; that
    `Edit` has `tool_input.new_string` and `Write`
    `tool_input.content`; whether `tool_response.structuredPatch`
    has a `newStart` (then the recipe needs no search for the
    line); whether a `MultiEdit` tool still exists; and the hook
    entry in `settings.json` as the documentation shows it.
  * *macOS* (nobody has one at hand; CI has no macOS job). The
    reading of `notify`'s kqueue backend behind question 7 is not
    tried on a Mac. It matters to this milestone only if question 7
    is answered otherwise. The same reading says that markdown 5's
    reload, which watches an open file's directory, would miss a
    write in place to that file on macOS; that is not this
    milestone's, and it is a release 2 bug story if a Mac confirms
    it.
  * *`jq` in CI* (the orchestrator, no human): the three check jobs
    need it before agent-hook-recipe's test can pass there; the
    story adds the line.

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

## Mutants, 2026-12-07

Run on `main` at 4de9552b (in the `verify-main` worktree), `-j 2`, an
empty `XDG_CONFIG_HOME`. The milestone's code is the lines still in
`main` that came from the five stories' own commits (the commits of
each story branch, `git blame` at HEAD), as for git 1. codeless-core
ran with `--features tree-sitter` and with one test skipped,
`fs_root.rs`'s `without_a_path_or_document_the_root_is_that_of_the_working_directory`:
cargo-mutants copies the tree without `.git`, so that test cannot pass
in the copy. No other baseline test failed.

| crate | found | caught | missed | unviable |
|---|---|---|---|---|
| codeless-fs | 64 | 52 | 6 | 6 |
| codeless-nav | 7 | 7 | 0 | 0 |
| codeless-tui | 7 | 6 | 1 | 0 |
| codeless-core | 80 | 47 | 15 | 18 |
| codeless-config, xtask | 0 | | | |

The 22 survivors: `tree_watch.rs` (the `unwatched` reason, `Drop`
stopping the thread, `unwatch`, the `&&` in `Tree::scan`, `forget`,
`is_file`), core's `commands/changes.rs` (`TreeWatcher::unwatched`
passed on; the reload hold in `note_reload`; `arm_timer`; the revision
in `list`; the held-change order in `drain`; `decide`'s hold boundary),
`drain_changes` and `Session::settle` (when the watch is synced), and
the tui's `pause_following`. They say that the feed's timing (the
hold, the timer) and the watcher's clean-up and its "not watched"
message are checked by what happens, not at their boundaries. Story
ext-4-mutants adds their tests; the milestone is ticked after it.

## Demo, 2026-12-10

Andreas ran the milestone demo on a release build of `main` 0c6682b3
(section 4 of that day's demo file): `user.follow state=start`, the
viewer jumping to each written file, `nav.back` over the jumps, `j`
pausing it, `resume`, `stop`. "demo 4 ok". Found: the status line does
not say that following is on (release 2 follow-in-status). Milestone
ticked.
