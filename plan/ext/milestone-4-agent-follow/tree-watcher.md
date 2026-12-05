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

## Adjusted (2026-11-15, against the code)

Supersedes the 2026-10-28 section where the two differ.

* **Stale.**
  * "`Watcher::watch_tree(root)` on the existing type." Since release
    2's watch-failure fix (2026-10-31) core holds the file watcher
    behind the `FileWatcher` trait and a `WatcherFactory`
    (`crates/codeless-core/src/watch.rs`: started on the first file,
    started again after a failure, a reason kept per file), and
    `Watcher` keeps its `notify` handle outside its thread, so the
    thread cannot add a watch for a directory that appears. The tree
    mode is a type of its own, `TreeWatcher`, in the same crate on the
    same backend, in a new file; `watch.rs` only makes `into_io` and
    `locked` `pub(crate)`. The file watcher, which reload depends on,
    is not changed. The cost is one more inotify instance while a
    tree is watched (this machine allows 1024).
  * "Reports carry the last kind seen." `fs::write` of a new file is
    a create and a modify in one window, so the first criterion
    (`created`) and that rule contradict each other, and the kinds
    `notify` reports differ per backend. The kind comes from what the
    watcher knows instead: it keeps the names it listed in each
    watched directory, and at the end of a window a path is `created`
    when it was not known and is there, `modified` when known and
    there, `removed` when known and gone, and nothing when it came
    and went. A save by rename over the file is `modified`.
  * "A change to `.gitignore` is reported as any file's." It is a
    hidden file, and the walk's defaults leave hidden files out
    (`WalkOptions::default()`), so it is not reported. The rules for
    files are asked again in every window (below); those for
    directories are read when the watch starts.
  * "The ignore matcher is a `GitignoreBuilder`." One builder has one
    root, so nested `.gitignore` files anchor wrongly. Whether a file
    is excluded is asked of the walk itself: the thread lists the
    file's directory at depth one with the walk's own filters (the
    `ignore` crate reads the parents' rule files), and never builds a
    matcher by hand. A differential test against `walk` holds it.
* **New since then.**
  * *Starting may not block.* `user.changes state=start` is a
    command, and no command may hold the main loop for more than a
    frame (`CLAUDE.md`, hard rules); a walk of a large tree with one
    watch per directory does. `TreeWatcher::new` watches the root
    itself and returns; the thread walks the rest. An error from
    `new` is the root's (not a directory, the watch limit). A
    directory that cannot be watched during the walk ends the walk,
    leaves what is watched running, and is said by `unwatched()`
    (question 6 in the notes).
  * *A directory that appears is scanned.* `mkdir -p a/x/y` followed
    at once by a write creates `y` and the file before `a/x` is
    watched. When a directory's creation is reported the thread
    watches it, walks it (the same filters) and reports the files
    already in it as `created`.
  * *kqueue cannot do this.* On macOS the build uses `notify`'s
    kqueue backend (`macos_kqueue`, no C). Read in notify 8.2.1
    (`kqueue.rs`): a watch on a directory reports only that the
    directory was written, never a write to a file already in it,
    and names as created the first entry it does not watch. A tree
    watch there needs one descriptor per file. `TreeWatcher::new`
    refuses on that backend (`notify::RecommendedWatcher::kind()`,
    read at run time, so no `cfg`), with an error that says so
    (question 7 in the notes).
* **The API, fixed here so that change-feed can be written beside it**
  (re-exported from `codeless_fs`):

  ```rust
  pub enum ChangeKind { Created, Modified, Removed }
  pub struct Change { pub path: PathBuf, pub kind: ChangeKind }
  impl TreeWatcher {
      /// Watches `root` and returns; the rest of the tree is walked
      /// on the watcher's thread. `on_change` is called from that
      /// thread, once per `DEBOUNCE` window, files only.
      pub fn new(root: &Path, on_change: impl Fn(Vec<Change>) + Send + 'static)
          -> io::Result<TreeWatcher>;
      pub fn watched_directories(&self) -> usize;
      /// True until the first walk has ended.
      pub fn is_scanning(&self) -> bool;
      /// Why part of the tree is not watched, if so.
      pub fn unwatched(&self) -> Option<String>;
  }
  ```

  Dropping it ends the watch; there is no `unwatch_tree`.
* **Files touched:** `crates/codeless-fs/src/tree_watch.rs` (new),
  `crates/codeless-fs/src/lib.rs` (the re-export),
  `crates/codeless-fs/src/watch.rs` (two visibilities only),
  `crates/codeless-fs/tests/tree_watch.rs` (new). No new crate.
* **Tests.** One `TreeWatcher` per test and trees of a few
  directories, as before. The kind rule and the kqueue refusal are
  pure functions with unit tests in the module, as `into_io` has.
  The existing `coalesce` property test covers the window; this
  story names no new property test.
* **Split roles:** none: a library in `codeless-fs`, no sanitising
  and no loop.
* **Points 3 → 5**: the walk off the caller's thread, the scan of a
  new directory, the kinds from state and the differential test came
  in.
* **Model:** opus (sonnet before): two threads, a race the tests must
  provoke, and three backends.

## Acceptance criteria

Corrected 2026-11-15.

- [x] `TreeWatcher::new` on a fixture tree with `a/`, `a/b/` and
      `target/` (ignored by a `.gitignore`): once `is_scanning()` is
      false, `watched_directories()` counts the root, `a` and `a/b`
      but not `target`; a file written under `a/b/` is reported
      `created`, the same file rewritten `modified`, and deleted
      `removed`.
- [x] Never reported: a file under `target/`; a file matched by a
      `.gitignore` pattern in a watched directory, when it is
      written, rewritten and removed; a hidden file; a directory.
- [x] `a/x/y/` created with `create_dir_all` and a file written into
      it at once: the file is reported `created`, and a second file
      written there later is reported too.
- [x] Ten writes to one file within a window are one report,
      `modified`; a file created and removed within one window is no
      report; a save by rename over a known file is `modified`.
- [x] Differential: in a fixture tree with a nested `.gitignore`, a
      negated pattern, an `.ignore` file and hidden files, the files
      whose write is reported are exactly those
      `walk(root, WalkOptions::default())` lists.
- [x] `new` on a path that is not a directory is an error. A
      directory watch that fails during the walk leaves the watcher
      running and `unwatched()` gives the reason (a unit test with a
      watch that fails). The kqueue backend is refused with an error
      that names it (a unit test of the function that decides).

## As built (2026-12-05)

* `crates/codeless-fs/src/tree_watch.rs` (new): `TreeWatcher`,
  `Change`, `ChangeKind` as fixed in the 2026-11-15 section,
  re-exported from `codeless_fs`. `new` refuses kqueue (`refuse`, from
  `RecommendedWatcher::kind()` at run time, no `cfg`), takes the root
  absolute, errs when it is not a directory, watches it and spawns the
  thread `codeless-tree-watch`, which owns the `notify` handle so it
  can watch directories that appear. The thread walks the tree once
  (`is_scanning()` true until then), then settles one `DEBOUNCE`
  window after another.
* The kind rule is `kind_of(known, there)`. A window keeps, per path
  first named, whether it was known when the window began, so a file
  found by the walk of a new directory stays `created` when its own
  event comes in the same window. A file that is still there but now
  left out by the rules is forgotten without a report. A watched
  directory that is gone is unwatched with everything under it, and
  its known files are `removed`.
* Whether a file counts is asked of the walk: `Listing::of(dir)` walks
  the directory at depth one with `walk`'s own builder. For that,
  `walk.rs` gives the crate `builder(root, options)` (the filters,
  name order, `.git` never entered) and `is_listed_file` (the text
  check); `walk_typed_while` uses both, unchanged in behaviour. This
  file was not in the story's file set: a refactor so the two cannot
  drift, held by the differential test.
* `watch.rs`: `locked` and `into_io` are `pub(crate)`, nothing else.
* Tests: `crates/codeless-fs/tests/tree_watch.rs` (eight tests, one
  watcher each; absence is shown by a sentinel file written last and
  waited for, not by a sleep) and four unit tests in the module (the
  kind rule, kqueue refused, other backends taken, a watch that fails
  through a fake `Watch`).
* Not handled: `notify`'s rescan flag (an inotify queue overflow) is
  ignored, so changes lost in an overflow are not reported until the
  file changes again. Windows (`ReadDirectoryChangesW`, one handle per
  directory) is not tried here.

## Execution notes

* **Crates:** codeless-fs.
* **Commands:** none (library-level; `user.changes` in the next
  story).
* **Depends on:** none.
* **Model:** opus.
