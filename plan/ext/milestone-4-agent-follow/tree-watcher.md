# Tree watcher

As a reviewer of agent-written code
I want codeless to notice every file that changes under the project
root, except what the project ignores
so that the change feed has something to show without polling.

## Refinement

* Adds a tree mode to `codeless_fs::watch`: `Watcher::watch_tree(root)`
  watches every directory under `root` that the project's ignore
  rules do not exclude (`.gitignore`, `.ignore`, hidden directories,
  the `ignore` crate's standard filters, as `walk` applies them), one
  non-recursive watch per directory, so `target/` and `node_modules/`
  cost nothing. A directory created later under a watched one is
  watched when its creation is reported, unless the rules exclude it.
* Reports carry the kind of change: `created`, `modified`, `removed`,
  one per distinct path per debounce window, the last kind seen for
  the path winning. The window is the module's `DEBOUNCE` (100 ms).
* A file the rules exclude is never reported, whichever directory it
  is in. The rules are read when the tree watch starts; a change to
  `.gitignore` itself is reported as any file's, and the feed may
  restart the watch on it.
* `unwatch_tree` ends it. Dropping the watcher ends everything, as
  today.
* Split out of change-feed on 2026-10-28, because the existing watcher
  watches files, not trees, and has no ignore rules.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * `crates/codeless-fs/src/watch.rs`: `Watcher::new(on_change)` runs
    a `notify::RecommendedWatcher` and a thread of its own; `watch(path)`
    adds the file's parent directory non-recursively and the file's
    name to the filter set; `unwatch(path)`; `coalesce(events, window)`
    groups timestamped events into reports and is property-tested;
    `DEBOUNCE` is 100 ms. The thread drops `EventKind::Access` and
    reports distinct paths. The tree mode adds a second filter set
    (the directories of the tree and the ignore matcher), reports
    `(PathBuf, ChangeKind)` and maps `EventKind::Create`, `Modify`
    and `Remove` onto the three kinds (a rename is a `removed` and a
    `created`).
  * The ignore rules: `crates/codeless-fs/src/walk.rs` builds an
    `ignore::WalkBuilder` with `standard_filters(options.ignore)`;
    the same crate's `gitignore::GitignoreBuilder` builds a matcher
    for arbitrary paths (`matched_path_or_any_parents`), which the
    thread applies to each reported path. The directories to watch
    come from the same walk, directories only.
  * Tests: `crates/codeless-fs/tests/` has the watcher's tests
    (temporary directories, a real `notify`, generous timeouts); the
    inotify instance limit on this machine is a known hazard (nav 5's
    watch tests), so each test makes one watcher and small trees.
* **Files touched:** `crates/codeless-fs/src/watch.rs`, its tests
  under `crates/codeless-fs/tests/`; `THIRD-PARTY.md` only if a new
  crate is needed (none expected: `notify` and `ignore` are in the
  stack).
* **Split roles:** none.
* **Points:** 3.
* **Model:** sonnet.

## Acceptance criteria

- [ ] `watch_tree` on a fixture tree with `a/`, `a/b/` and `target/`
      (ignored by a `.gitignore`) reports a file written under `a/b/`
      as `created` and one rewritten there as `modified`, with
      `watched_directories()` counting `a` and `a/b` but not
      `target`.
- [ ] A file written under `target/` is never reported, and a file
      matched by a `.gitignore` pattern in a watched directory is
      never reported.
- [ ] A directory created under `a/` after the watch started is
      watched: a file written in it afterwards is reported.
- [ ] A file removed is reported as `removed`; ten writes to one file
      within a window are one report, `modified`.
- [ ] Property test: the kind-aware `coalesce` keeps one entry per
      path per window, with the last kind seen, in order of first
      event.

## Execution notes

* **Crates:** codeless-fs.
* **Commands:** none (library-level; `user.changes` in the next
  story).
* **Depends on:** none.
* **Model:** sonnet.
