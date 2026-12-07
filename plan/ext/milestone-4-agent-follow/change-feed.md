# Change feed

As a reviewer of agent-written code
I want the files an agent is changing collected into a live feed
so that I can see what changed without polling the filesystem myself.

## Refinement

* Adds `user.changes`, returning a `results`-kind document
  (`docs/architecture.md`, Document model — the same document kind
  already used for search result lists) whose entries are recently
  changed files, most recent first: path, change kind (created,
  modified, removed), and a `Location` pointing at the changed range
  where known.
* Watching reuses the existing project-root watcher and ignore rules
  (`codeless-fs`, already built), composed in `codeless-core`, the
  crate where composition across domains happens
  (`docs/architecture.md`, Crates: "Rules"); this story does not add a
  second watcher, and `codeless-ext` does not depend on `codeless-fs`
  directly.
* Each change is also delivered live as a `user.changed` event
  (`events.subscribe patterns=["user.changed"]`), so a client does not
  have to re-poll `user.changes` to follow along.
* Bursts are coalesced: multiple writes to the same path within a short
  debounce window (300ms default, configurable) produce one event for
  that path, carrying the latest state — "the latest wins" per the
  milestone's design note.
* The results document's entries are capped (a configurable count,
  default 200); oldest entries drop off first, so a long agent run does
  not grow the document without bound.
* Out of scope: following the changes (next story) and the hook-driven
  alternative (agent-hook-recipe story); this story only produces the
  feed.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The watcher: tree-watcher's `Watcher::watch_tree(root)` in
    `crates/codeless-fs/src/watch.rs`, reporting `(path, kind)` per
    debounce window; its API is fixed in that story so this one can
    be written beside it. The root is `commands/fs.rs::default_root`
    (the current document's project root, else the working
    directory's), as `sym.index` takes it.
  * The thread to the main thread: the watcher's callback runs on the
    watcher's thread. It pushes the change into the feed's ring
    (`Arc<Mutex<..>>` in a `Changes` slot, capped by the option
    `changes.limit`), publishes `user.changed` on the bus (publishing
    from a thread is what `Worker::progress` does, `jobs/mod.rs`),
    and wakes the loop through the job waker (`Session::set_job_waker`
    stores it in `Jobs`; `Jobs` gains `waker()` to hand a clone out;
    an `Event::JobFinished` with nothing finished is harmless: the
    loop collects, finds nothing, and the drain that follows
    `collect_jobs` runs). That is the only touch on the jobs
    framework.
  * The changed line (question 2 of the milestone): when the path is
    an open document, the handler compares the open revision's text
    (`Open::get(path).text`, a `TextStore`) with the file on disk,
    line by line from the top, and `line` is the first that differs
    (the shorter text's end when one is a prefix of the other); the
    comparison runs when the change is handled on the main thread,
    before the watcher's queued `doc.reload` of the same file
    replaces the revision (both are events of the same loop; the
    feed's wake comes first because the feed publishes before the
    reload is queued, which the test checks). A file not open has
    `line` 1.
  * The document: `results_document("results:user.changes", entries)`
    (`commands/search.rs`), one line per change, newest first, the
    text `<kind>  <path>:<line>` and the target `path:line`, opened
    with `Open::jump_derived` the first time and refreshed with
    `Open::replace_derived` when it is current (`commands/open.rs`),
    as `search.tree` does.
  * The option: `changes.limit`, registered in
    `codeless_config::Options::builtin` (an integer, default 200, at
    least 1), read when a change is recorded.
  * Tests: `crates/codeless-core/tests/reload_watch.rs` is the
    pattern for a real watcher in a core test (temporary files,
    generous timeouts, settle windows that only bound what must not
    happen); `crates/codeless/tests/serve.rs` for the black-box case
    with `events.subscribe patterns=["user.changed"]` on a second
    connection.
* **What the story got wrong or left open.**
  * "Reuses the existing project-root watcher": there was none; the
    tree watcher is its own story, and this one composes it.
  * "A `Location` pointing at the changed range where known": a line,
    by question 2; no range.
  * "300 ms default, configurable": the watcher's 100 ms, no option
    (question 3).
  * The feed starts on demand: `user.changes state=start`, `stop`;
    `user.changes` with no `state` lists; listing with the feed
    stopped returns `watching: false` and the entries kept so far
    (question 1). A root that cannot be watched is 1004
    `changes.unwatchable`.
  * `codeless-ext` was listed; nothing pure is needed, so the crate is
    not touched. Composition is `codeless-core`'s (`architecture.md`,
    Crates: "Rules").
* **Adjusted 2026-12-06 (orchestrator):** since release 2
  key-turn-settle, `Session::dispatch`, `feed_key`, `key_timeout`,
  `collect_jobs` and `wait_job` all end in one private
  `Session::settle(always_sync)`; the drain is one call there, before
  `publish_entered`, and `settle`'s watch sync also runs when the
  drain published. The tree watcher rescans after an overflow
  (ext 4 tree-watch-overflow); its reports reach the feed as any
  other window's.
* **Files touched:** `crates/codeless-core/src/commands/changes.rs`
  (new: the `Changes` slot, `user.changes`, the event, the line),
  `commands/mod.rs`, `jobs/mod.rs` (`waker()`),
  `crates/codeless-config/src/lib.rs` (the option), tests under
  `crates/codeless-core/tests/` and `crates/codeless/tests/`,
  `docs/configuration.md` (a section "Following an agent": the
  feed, the event, the option).
* **Split roles:** none.
* **Points 5 → 4**: the watcher left for tree-watcher; the wake, the
  line and the on-demand start came in.
* **Model:** sonnet.

## Adjusted (2026-11-15, against the code)

Supersedes the 2026-10-28 section where the two differ.

* **Stale.**
  * "`Watcher::watch_tree(root)`": the tree watcher is
    `codeless_fs::TreeWatcher` (the API is in tree-watcher's section
    of this date), an instance of the feed's own, held in the
    `Changes` slot. Core's file watcher (`watch.rs`, the `FileWatcher`
    trait and its factory, release 2's fix of 2026-10-31) is not
    widened.
  * "The watcher's thread publishes `user.changed`": the event
    carries `line`, which is known only on the main thread. The
    thread only pushes the changes onto the slot's queue and wakes
    the loop; the event is published when the queue is drained.
  * "The feed's wake comes before the watcher's queued `doc.reload`":
    it does not. The file watcher and the tree watcher are two
    threads with a window each, so the order is not fixed, and a
    test that checks it would be flaky. And since markdown 5 a
    reload finds every location again by its text, a whole line
    (release 2), so a jump made before the reload drifts: after an
    insertion the old line's text is further down, and the cursor
    follows it. The line and the event therefore come *after* the
    reload:
    * `doc.reload` says where the text changed: its result and
      `doc.reloaded` gain `line`, the first line that differs from
      the revision before, absent when none does and for standard
      input. A pure function beside `re_anchor_location` in
      `codeless-nav` finds it; `replace` in `commands/doc.rs` calls
      it with the old and the new text and, when the feed is
      running, leaves the answer in the `Changes` slot
      (`other_state`, as it reads `Watch`), also when the reload
      fails.
    * Draining, per change: `removed` is published with no `line`. A
      file that is not open is published with `line` 1. An open
      document whose reload has been noted since the change arrived,
      or was noted and not yet used, is published with that line
      (1 when no line differs). An open document the file watcher
      watches (`Watch`: one read-only accessor) and whose reload has
      not come stays in the queue; the reload's own dispatch drains
      again. An open document the file watcher does not watch (no
      poster, or `doc.info`'s `unwatched`), or one held for more
      than a second, is reloaded by the drain itself (`doc.reload`
      through the registry) and published with the line that gives.
    * So the outcome is the same whichever comes first, and a test
      can say so without a clock (below).
  * "`Jobs` gains `waker()`": still so, and still the only touch on
    the jobs framework. `Session::collect_jobs` runs `sync_watch`
    only when a follow-up ran; it must also run when the drain
    published, since follow mode opens documents there.
  * "`user.changes` is a `user.*` command codeless ships": since ext
    2 these are listed in `SHIPPED` (`commands/user.rs`), and a
    declaration of the same name replaces one. `user.changes` joins
    the list; a reader's `[commands.changes]` replaces it, as the
    contract says.
  * "A root that cannot be watched is 1004": the root itself, or a
    system whose watcher cannot watch a tree (kqueue; question 7 in
    the notes). A directory further down that cannot be watched
    leaves the feed running, and the result says `unwatched` with
    the reason, as `doc.info` does for a file (question 6).
* **New since then.**
  * *Starting does not block.* `state=start` returns when the root
    is watched; the result has `scanning`, true until the tree has
    been walked, and a test or a script waits on it.
  * *The seam.* Core takes the tree watcher through a factory, as it
    takes the file watcher (`Session::set_watcher_factory`,
    `tests/watch_failure.rs`): `Session::set_tree_watcher_factory`,
    whose fake hands the test the function the watcher would call.
    Every command-level test pushes its changes through it, with no
    inotify and no waiting; one test in core and one black box use
    the real watcher.
  * *The drain is one function.* `Session::dispatch`, `feed_key`,
    `key_timeout`, `collect_jobs` and `wait_job` each call one new
    function in `commands`, before `publish_entered`, so that hooks
    see `user.changed` (a `[hooks."user.changed"]` works with no
    more code). Follow mode adds itself inside that function and
    does not edit `session.rs`.
  * *No state file.* The feed keeps nothing between runs, so the
    private-file helper of release 2 is not involved.
* **Adjusted 2026-12-06 (orchestrator):** since release 2
  key-turn-settle, `Session::dispatch`, `feed_key`, `key_timeout`,
  `collect_jobs` and `wait_job` all end in one private
  `Session::settle(always_sync)`; the drain is one call there, before
  `publish_entered`, and `settle`'s watch sync also runs when the
  drain published. The tree watcher rescans after an overflow
  (ext 4 tree-watch-overflow); its reports reach the feed as any
  other window's.
* **Files touched:** `crates/codeless-core/src/commands/changes.rs`
  (new), `commands/mod.rs`, `commands/user.rs` (`SHIPPED`),
  `commands/doc.rs` (`replace`, the reload's result),
  `crates/codeless-core/src/watch.rs` (the accessor),
  `jobs/mod.rs` (`waker()`), `session.rs` (the five calls, the
  factory setter), `lib.rs` (the seam's names),
  `crates/codeless-nav/src/` (the first differing line, with its
  tests), `crates/codeless-config/src/lib.rs` (`changes.limit`),
  tests under `crates/codeless-core/tests/` and
  `crates/codeless/tests/`, `docs/configuration.md` ("Following an
  agent": the feed, the event, the option; "Files that change": the
  `line`), and the generated command reference.
* **Split roles: yes** (none before). The story adds a source of
  wake-ups to the main loop and a step that every turn of it runs,
  its ordering against `doc.reload` is what the 2026-10-28 design
  got wrong, and file names from disk reach the terminal through
  the results document. The first agent writes the `red:` commits
  through the seam: the two orders of change and reload give the
  same event; a change held for an unwatched document; a file name
  with an escape, a newline and a bidi control is shown replaced in
  `results:user.changes` (`flat`); and the criteria below. The
  second implements and does not edit them.
* **Points 4 → 6**: the reload's `line`, the held change, the seam
  and the result's `scanning` and `unwatched` came in.
* **Model:** opus for the tests, sonnet for the implementation
  (sonnet for both before).

## As built

* **The wake and the queue.** `TreeWatcherFactory` hands the feed's sink
  to the tree watcher (the system's `codeless_fs::TreeWatcher`, or a
  test's fake). The sink runs on the watcher's thread: it checks an
  `active` flag (cleared by `state=stop`, so a window in hand after a
  stop does nothing), pushes the changes with their arrival time onto
  a `Mutex<Vec>` queue, and calls `Jobs::waker()`, a handle that calls
  the job waker as it is set now or later. Nothing else runs there.
* **The drain.** `commands::changes::drain`, called from
  `Session::settle` after `follow_up` and before `publish_entered`;
  `settle` syncs the file watch also when it returned true. It moves
  the queue into the slot's held list and decides each change in
  order: `removed` is published with no line; a file not open, line 1;
  an open document with a reload noted (`Changes::note_reload`, called
  by `doc.reload`'s `replace`, and by its handler when the read
  fails, only while the feed runs) gets that line (1 when none);
  an open document that the file watcher watches
  (`Watch::is_watched`) waits; one it does not watch, or one held for
  a second, is reloaded by the drain (`doc.reload` through the
  registry) and published with the line that gives. A waiting path
  keeps its later changes behind it. A held change arms one thread
  that sleeps a second and wakes the loop, since nothing else would.
* **Where it differs from the text above.** A noted reload counts for a
  change that arrived at most a second after it (not "not yet used"
  at any age), so a manual `doc.reload` long ago gives a later change
  no stale line. The list is a ring of changes (the same path may
  appear more than once), not one entry per file. `removed` entries
  have no `line` and no link target. `doc.reload`'s existing test
  `reload_of_a_changed_file_returns_its_info_with_the_revision_one_higher`
  in `tests/reload.rs` compares the whole result with `doc.info`
  minus `stage`; with `line` in the result it also has to remove
  `line` too; the implementer did not edit it (split roles), so the orchestrator must.

## Acceptance criteria

Corrected 2026-11-15.

- [ ] After `codeless ctl user.changes state=start` on a project
      where two files are then modified, `codeless ctl user.changes`
      returns `watching: true`, `scanning: false` and two entries,
      most recently changed first, and opens `results:user.changes`
      as the current document, one line per entry linking to
      `path:line`; a second `user.changes` refreshes it in place
      without a history entry.
- [x] A file write inside the project root produces one `user.changed`
      event (a second connection subscribed to it) carrying the file's
      `path`, `kind` `modified` and `line` 1 for a file not open; a
      file deleted, `kind` `removed` and no `line`.
- [ ] For an open document whose third line was changed, the event
      has `line` 3 and comes after `doc.reloaded` of that file,
      whichever of the change and the reload reached the session
      first (both orders, through the seam); `doc.reload`'s result
      and `doc.reloaded` carry `line` 3 too, and no `line` when the
      file did not change.
- [ ] An open document that the file watcher does not watch is
      reloaded by the feed, and its event has the line.
- [ ] Property test: for any two texts, every line before the first
      differing line is equal in both, that line differs or one text
      has ended there, and equal texts have none.
- [ ] A file matched by the project's ignore rules produces no event
      and no entry (the real watcher).
- [ ] Ten writes to the same path produce one or more `modified`
      events for that path and none of another kind (the real
      watcher; adjusted 2026-12-06: which windows the writes fall in
      is the scheduler's, and the window rule itself is tested by
      construction in `codeless-fs`, release 2
      tree-watch-window-flaky).
- [ ] With `changes.limit = 2`, a third change evicts the oldest of
      the previous two from `user.changes`'s result.
- [ ] Before `state=start`, and after `state=stop`, a file change
      produces no event, and `user.changes` says `watching: false`
      with the entries kept so far; a root that cannot be watched is
      1004 `changes.unwatchable`; a watcher that says part of the
      tree is not watched gives `watching: true` and `unwatched`
      with its reason.
- [ ] A changed file whose name holds an escape character, a newline
      and a bidi control is one line of `results:user.changes` with
      each replaced, and its event carries the name as it is.
- [ ] A `[commands.changes]` declaration replaces `user.changes`, as
      one named `open_editor` replaces that command.

## Execution notes

* **Crates:** codeless-core, codeless-nav (the first differing
  line), codeless-config (the option).
* **Commands:** adds user.changes; `doc.reload` and `doc.reloaded`
  gain `line`.
* **Depends on:** tree-watcher (merged first), ext/milestone-1 (the
  `user` namespace's commands codeless ships, ext 2 question 1).
* **Model:** opus for the tests, sonnet for the implementation.
