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

## Acceptance criteria

- [ ] After `codeless ctl user.changes state=start` on a project
      where two files are then modified, `codeless ctl user.changes`
      returns `watching: true` and two entries, most recently changed
      first, and opens `results:user.changes` as the current
      document, one line per entry linking to `path:line`; a second
      `user.changes` refreshes it in place without a history entry.
- [ ] A file write inside the project root produces one `user.changed`
      event (a second connection subscribed to it) carrying the file's
      `path`, `kind` `modified` and `line` 1 for a file not open; for
      an open document whose third line was changed, `line` 3.
- [ ] A file matched by the project's ignore rules produces no event
      and no entry.
- [ ] Ten writes to the same path within the debounce window produce
      exactly one event for that path.
- [ ] With `changes.limit = 2`, a third change evicts the oldest of
      the previous two from `user.changes`'s result.
- [ ] Before `state=start`, and after `state=stop`, a file change
      produces no event, and `user.changes` says `watching: false`;
      a root that cannot be watched is 1004 `changes.unwatchable`.

## Execution notes

* **Crates:** codeless-core, codeless-config (the option).
* **Commands:** adds user.changes.
* **Depends on:** tree-watcher (the API; the merge can come later),
  ext/milestone-1 (the `user` namespace's commands codeless ships,
  ext 2 question 1).
* **Model:** sonnet.
