# ext 4's surviving mutants

As a maintainer
I want a test for each mutant that survived ext 4's milestone-end run
so that the tree watcher, the change feed and follow mode's pause are pinned.

## Refinement

* The run of 2026-12-07 (`notes.md`, "Mutants, 2026-12-07") left 22
  survivors:
  * `crates/codeless-fs/src/tree_watch.rs:153:9: replace TreeWatcher::unwatched -> Option<String> with None`
  * `crates/codeless-fs/src/tree_watch.rs:159:9: replace <impl Drop for TreeWatcher>::drop with ()`
  * `crates/codeless-fs/src/tree_watch.rs:253:9: replace <impl Watch for RecommendedWatcher>::unwatch with ()`
  * `crates/codeless-fs/src/tree_watch.rs:313:43: replace && with || in Tree::scan`
  * `crates/codeless-fs/src/tree_watch.rs:460:9: replace Tree::forget with ()`
  * `crates/codeless-fs/src/tree_watch.rs:578:5: replace is_file -> bool with false`
  * `crates/codeless-tui/src/mouse.rs:524:53: replace && with || in pause_following`
  * `crates/codeless-core/src/commands/mod.rs:56:5: delete ! in drain_changes`
  * `crates/codeless-core/src/session.rs:278:36: replace || with && in Session::settle`
  * `crates/codeless-core/src/commands/changes.rs:79:9: replace <impl TreeWatch for TreeWatcher>::unwatched -> Option<String> with None` (also `with Some(String::new())` and `with Some("xyzzy".into())`)
  * `crates/codeless-core/src/commands/changes.rs:161:60: replace > with == in Changes::note_reload` (also `with <` and `with >=`)
  * `crates/codeless-core/src/commands/changes.rs:161:49: replace + with - in Changes::note_reload`
  * `crates/codeless-core/src/commands/changes.rs:161:56: replace * with / in Changes::note_reload`
  * `crates/codeless-core/src/commands/changes.rs:195:9: replace Changes::arm_timer with ()`
  * `crates/codeless-core/src/commands/changes.rs:414:58: replace + with * in list`
  * `crates/codeless-core/src/commands/changes.rs:449:63: replace == with != in drain`
  * `crates/codeless-core/src/commands/changes.rs:468:12: delete ! in drain`
  * `crates/codeless-core/src/commands/changes.rs:495:45: replace < with <= in decide`
* What they say, read before writing tests:
  * `tree_watch.rs`: the "why part of the tree is not watched" reason
    (`unwatched`, here and passed on by core) is never asserted to be
    present or to be the real text; dropping a `TreeWatcher` is not
    shown to stop its thread; `unwatch` and `forget` (a directory that
    is gone, and the files known under it) are not checked to remove
    the watch and the files; `scan`'s `&&` (a listed file) and
    `is_file` (a regular file against a link or a directory) lack a
    case on each side.
  * `changes.rs` `note_reload` (line 161): the time a noted reload is
    kept (`HOLD * 2`) is not tested at its edge, before and after.
    `arm_timer` (the wake-up for held changes), `list`'s revision (+1
    on each republish), `drain`'s order of changes on one path and its
    arming of the timer, and `decide`'s `elapsed() < HOLD` at exactly
    the hold are not pinned. Some of these may be timing that a test
    cannot hit exactly; then record the mutant as accepted in "As
    built", with the reason.
  * `drain_changes` (`!published.is_empty()`) and `Session::settle`
    (`followed || drained`): the watch is not shown to be synced after
    a drain that published, and not after one that did not.
  * `mouse.rs` `pause_following`: a gesture while following and not
    paused pauses; while not following, or already paused, it
    dispatches nothing (`&&` against `||`).
* Tests only; if a test shows a real bug, fix it in the same story with
  a `red:` commit, and say so in "As built". Re-run `cargo mutants` on
  the touched functions to show them caught.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [x] A test for each survivor, or a reason in "As built" that it is
      equivalent or not worth its run time; `cargo mutants` scoped to
      the survivors' functions misses none of the others.

## Execution notes

* **Crates:** codeless-fs (`tree_watch.rs` tests), codeless-core
  (`commands/changes.rs`, `commands/mod.rs`, `session.rs` tests),
  codeless-tui (`mouse.rs` tests).
* **Depends on:** nothing open.
* **Model:** sonnet.

## As built

Tests only; no bug found, so no `red:` commit (the tests pin existing
behaviour and pass at once; `cargo xtask red` needs `--allow-none`).
Each test's mutants were checked by the scoped `cargo mutants` runs
below, which is the same as applying them by hand.

* `crates/codeless-fs/src/tree_watch.rs` (new tests in its test
  module):
  * `Tree::forget`, a directory that is gone: it and the directories
    under it are unwatched (`sub`, `sub/deeper`, not `subway`), the
    files known under it are removed, the rest is kept, through
    `settle` and through a rescan. Kills `forget -> ()` (line 460).
  * `scan` lists a regular text file and neither a symlink to it nor a
    binary file (an extensionless file with a NUL byte), the two cases
    that tell `&&` from `||` (line 313).
  * A known file that became binary is there but not a change to tell,
    through `settle` and through a rescan. Kills `is_file -> false`
    (line 578).
  * `Watch::unwatch` on a real `notify` watcher: an event arrives while
    the directory is watched, and none for a file written after it is
    let go. Kills `unwatch -> ()` (line 253).
* `crates/codeless-fs/tests/tree_watch_unwatched.rs`: a subdirectory
  the process cannot read (mode 000) cannot be watched, and the real
  `TreeWatcher::unwatched` names it; a tree without one says `None`.
  Kills `unwatched -> None` (line 153). The test returns at once when
  permissions do not bind the process (root).
* `crates/codeless-fs/tests/tree_watch_drop.rs`: the closure given to
  the watcher owns a guard that sleeps 200 ms when the watcher's
  thread ends; dropping the watcher must have waited for it. Kills
  `Drop::drop -> ()` (line 159).
* `crates/codeless-core/tests/changes_edges.rs`, on the change feed's
  fake tree watcher (a real one only for the first test):
  * the system watcher on a tree with a directory it cannot read: the
    feed's `unwatched` names it, and is absent for a whole tree. Kills
    the three `TreeWatch for TreeWatcher::unwatched` mutants
    (`None`, `Some("")`, `Some("xyzzy")`, `changes.rs:79`).
  * a reload noted, then 550 ms of sleep (more than a quarter of the
    two holds a note is kept, less than the hold), then another
    document's reload, then the change of the first: the change still
    gets the first reload's line (3). Kills `note_reload` at 161:49
    (`+` to `-`), 161:56 (`*` to `/`) and 161:60 (`>` to `==` and `<`).
    The sleep only needs to be exceeded, so a loaded machine can only
    lengthen it; the other side is the hold of one second, 450 ms away.
  * a change to an open watched document with no reload is held, and
    the loop is woken once the hold is over, after which the change
    publishes with the line the feed's own reload found (the wake is
    waited for with a timeout that only bounds a failure). Kills
    `arm_timer -> ()` (line 195). A change to a file not open is
    published at once and no wake follows within 1.5 s. Kills
    `delete !` at 468.
  * `[modified, removed]` for one path in one window: the removal does
    not pass the change that waits for its reload, and they publish in
    that order. Kills `== -> !=` at 449.
  * two lists with a change between: the results document's revision is
    one more. Kills `+ -> *` at 414.
  * with every file watch failing and counted (a retry per sync), a
    change that follow mode acts on opens a document and the watch has
    been tried for it when the turn settles, with no command after;
    `collect_jobs` with nothing published does not try again. Kills
    `delete !` in `drain_changes` and `|| -> &&` in `Session::settle`
    (`session.rs` has no change).

Equivalent mutants, with no test:

* `changes.rs:161:60` (`>` to `>=`) in `note_reload` and
  `changes.rs:495:45` (`<` to `<=`) in `decide`: they differ only when
  two `Instant`s are equal to the nanosecond (`noted.at + 2 * HOLD ==
  now`, `arrived.elapsed() == HOLD`). No test can make a clock stop
  there; the hold has no clock seam, and adding one is a change to the
  feed's code, not a test.
* `mouse.rs:524:53` (`&&` to `||` in `pause_following`): the only
  extra dispatch the mutant makes is `user.follow state=pause` when not
  following (an error `follow.not_following`, which is ignored) or when
  already paused (sets `paused` to what it is); the session settles
  with the same watch afterwards. Nothing observable differs, through
  the viewer or the session. The cases that matter (a gesture while
  following pauses; one while not following leaves it as it is) are
  tested by `mouse_follow.rs`.

Proof, scoped `cargo mutants -j 2` (`--output` under
`/tmp/claude-1000/e4m`): codeless-fs `tree_watch.rs`: "57 mutants
tested in 2m: 52 caught, 5 unviable". codeless-core (`changes.rs`,
`commands/mod.rs`, `session.rs`, `-F` on the survivors' functions,
`--features tree-sitter`, with `without_a_path_or_document_the_root_is_that_of_the_working_directory`
skipped): "31 mutants tested in 8m: 2 missed, 27 caught, 2 unviable",
the two missed being `changes.rs:161:60 >=` and `495:45 <=`. codeless-tui
`mouse.rs` (`pause_following`): "4 mutants tested in 5m: 1 missed, 3
caught", the one missed being `mouse.rs:524:53`. The three are argued
above.
