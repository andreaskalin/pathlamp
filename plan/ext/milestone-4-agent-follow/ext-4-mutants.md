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

- [ ] A test for each survivor, or a reason in "As built" that it is
      equivalent or not worth its run time; `cargo mutants` scoped to
      the survivors' functions misses none of the others.

## Execution notes

* **Crates:** codeless-fs (`tree_watch.rs` tests), codeless-core
  (`commands/changes.rs`, `commands/mod.rs`, `session.rs` tests),
  codeless-tui (`mouse.rs` tests).
* **Depends on:** nothing open.
* **Model:** sonnet.
