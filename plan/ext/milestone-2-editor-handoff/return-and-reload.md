# Return and reload

As a reader
I want codeless to show the file's current content at the same place
after I quit my editor
so that an edit I just made is visible immediately, without a manual
reload.

## Refinement

* Builds on `open-in-editor`: once the foreground process exits, the
  command calls `doc.reload` on the same document, then resolves the
  pre-edit `Location`'s `anchor` against the reloaded content —
  matching markdown/milestone-5's reload-and-re-anchor behaviour
  (`docs/architecture.md`, Positions: "a location is re-anchored on
  reload instead of trusted blindly").
* If the editor exited non-zero, codeless still reloads (the reader may
  have saved before quitting with an error) and reports the exit status
  as an error-level message, not as a failure of the command itself.
* If the anchor no longer matches anything (the edited lines were
  deleted), the view falls back to the nearest earlier position still
  present, per the same re-anchoring rule.
* A document with no changes on disk still reloads without error; a
  reload is not conditional on detecting a change first, which keeps
  the behaviour simple and matches what `doc.reload` already does for
  any other trigger.
* Out of scope: diffing what changed; that belongs to a later track, if
  ever built.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The reload and the re-anchoring are markdown 5's and built:
    `doc.reload` (`crates/codeless-core/src/commands/doc.rs`)
    replaces the document one revision higher and finds every
    location in it again (`Open::reload` in `commands/open.rs`,
    `codeless_nav::re_anchor_location`): by offset when the text
    around it is unchanged, else by the text of its line, else by its
    heading, else by its line number, and reports the `stage`
    (`exact`, `text`, `heading`, `line`); `doc.reloaded` carries
    `path`, `revision` and `stage`. The story's "nearest earlier
    position" is that chain's `heading` and `line` stages.
    `crates/codeless-core/tests/reload.rs` has the fixtures (a line
    inserted above, the anchored line deleted).
  * The watcher: `Runtime::new` (`crates/codeless-core/src/runtime.rs`)
    gives the session a change poster that queues `doc.reload` for a
    changed open file, in the viewer and in `serve --headless`
    (`Session::set_change_poster`, `watch.rs`). While a `foreground`
    program holds the loop the event waits and runs on return. So in
    the demo the reload happens with nothing added.
  * What this story adds (question 2 of the milestone):
    `user.open_editor` stats the file (size and modification time)
    before the program starts and again in the job's follow-up
    (`Jobs::after`, output-handling), and dispatches `doc.reload
    path=` when they differ, so that a session whose watcher could
    not start, or a `codeless run` with no loop, reloads too. A
    second reload of the same text is harmless: `stage: exact`, one
    more revision.
  * The nonzero exit: the job's result has `exit`, `user.finished`
    carries it, and ext 1's status-line shows `user.open_editor: exit
    1: <stderr>` (its second criterion). Nothing in the tui changes.
  * Tests: `serve --headless`, `doc.open`, `nav.goto line=`, then
    `codeless ctl user.open_editor --wait` with a stub editor that
    rewrites the file (`sed -i`, or copies a second fixture over it);
    `doc.info` for the revision, `nav.history` for the current
    location's line, a second connection with `events.subscribe
    patterns=["doc.reloaded"]` for the stage. The no-watcher case is
    an in-process `Session` with no change poster and `wait_job`.
* **What the story got wrong or left open.**
  * "The command calls `doc.reload`, then resolves the anchor": the
    reload resolves it; the command only triggers one, and only when
    the file changed.
  * "A document with no changes still reloads": dropped. Nothing
    changed, nothing reloads, the revision stays (question 2).
  * "Reports the exit status as an error-level message": the result's
    `exit` and the status-line story's message; the criterion checks
    the result.
  * The crate was `codeless-ext`; nothing pure changes here. The
    follow-up needs `Jobs::after` from output-handling, which this
    story depends on.
* **Files touched:** `crates/codeless-core/src/commands/editor.rs`
  (the stat and the follow-up), tests under `crates/codeless/tests/`
  and `crates/codeless-core/tests/`, `docs/configuration.md` (two
  sentences in "The editor").
* **Split roles:** none.
* **Points:** 2 (unchanged).
* **Model:** sonnet.

## Acceptance criteria

- [ ] After a stub editor that rewrites the fixture file and exits 0,
      `codeless ctl user.open_editor --wait` returns `exit` 0 and
      `doc.info` shows a revision higher than before (a reload
      happened).
- [ ] On a fixture where the stub inserts a line above the position,
      the current location after return (`nav.history`'s current
      entry) is on the same text, one line lower; `doc.reloaded`'s
      `stage` is `exact` or `text`.
- [ ] A stub editor that rewrites the file and exits 1 still gets it
      reloaded; the result has `exit` 1 and the command is not an
      error.
- [ ] When the stub deletes the anchored lines, the location after
      return is found by heading or by line number (`stage` `heading`
      or `line`), not an error.
- [ ] A stub editor that changes nothing leaves the revision as it
      was, and no `doc.reloaded` is published.
- [ ] In a session with no change poster (an in-process `Session`
      without a `Runtime`, as `codeless run` is), a stub that rewrites
      the file still gets it reloaded: the command's own reload, not
      the watcher's.

## Execution notes

* **Crates:** codeless-core.
* **Commands:** changes user.open_editor (adds the reload after
  return).
* **Depends on:** open-in-editor; ext/milestone-1's output-handling
  (`Jobs::after`).
* **Model:** sonnet.
