# Return and reload

As a reader
I want codeless to show the file's current content at the same place
after I quit my editor
so that an edit I just made is visible immediately, without a manual
reload.

## Refinement

Rewritten on 2026-10-31 against the code, with the milestone's
question 2 decided (P82): the command reloads when the file changed,
and only then.

* **What is built already.** The reload and the re-anchoring are
  markdown 5's: `doc.reload path=` (`crates/codeless-core/src/commands/doc.rs`)
  replaces the document one revision higher and finds every location
  in it again (`Open::reload` in `commands/open.rs`,
  `codeless_nav::re_anchor_location`): by offset when the text around
  it is unchanged, else by the text of its line, else by its heading,
  else by its line number; it reports the `stage` (`exact`, `text`,
  `heading`, `line`) and publishes `doc.reloaded` `{path, revision,
  stage?}`. The story's "nearest earlier position" is that chain's
  `heading` and `line` stages. `crates/codeless-core/tests/reload.rs`
  has fixtures (a line inserted above, the anchored line deleted). A
  session with a change poster (the viewer, `serve --headless`)
  reloads a changed open file by itself, debounced 100 ms
  (`Runtime::new`, `watch.rs`), and while a `foreground` program holds
  the loop that event waits and runs after the command returns. Since
  watch-failure-shown the watcher is retried after every command and
  `doc.info` reports `unwatched?` while it is not watching; this story
  does not consult it, the stat below decides on its own.
* **What this story adds**, in `user.open_editor`'s handler
  (`crates/codeless-core/src/commands/editor.rs`, open-in-editor's):
  before `run_composed` starts the program, the handler takes the
  file's `std::fs::metadata` and keeps its `len()` and `modified()`
  (a `SystemTime`; nanoseconds where the filesystem has them); when
  `run_composed` returns (a `foreground` program has exited by then,
  so there is no follow-up and no `Jobs::after`) it takes them again
  and, when the pair differs, dispatches `doc.reload` with the
  document's `path` through the registry, as `user_context` dispatches
  `doc.text`. A metadata error is a value of its own in the
  comparison; a file that is gone after the editor is not reloaded
  (`doc.reload` would answer 1001 `doc.not_found`, and the watcher's
  rule is that a deleted file stays shown as it was). The reload's
  result is not merged into the job's result: the proof is `doc.info`'s
  `revision` and the `doc.reloaded` event. Because the reload runs
  inside the command's dispatch, `doc.reloaded` is published before
  `user.finished`.
* **A file that did not change** (the reader quit without saving)
  reloads nothing: the revision stays, no `doc.reloaded`. The story's
  earlier "reload even when nothing changed" is dropped (P82, 2). A
  rewrite of the same length within the modification time's
  resolution is missed by the stat; the watcher catches it in a
  viewer. Said in the documentation, not guarded.
* **In a viewer** the watcher's own reload may come after the
  command's: the same text again, `stage: exact`, one more revision.
  Harmless. Tests assert a revision higher than before and at least
  one `doc.reloaded`, never exactly one.
* **A GUI editor without its wait flag** returns at once; nothing has
  changed when it does, so nothing reloads then. In a viewer the
  watcher reloads the later save; under `codeless run`, which has no
  loop, nothing does. The documentation says so beside the wait flags.
* **A nonzero exit** reloads all the same when the file changed (the
  reader may have saved before quitting with an error): the job's
  result has `exit` 1, `user.finished` carries it, and ext 1's status
  line shows `user.open_editor: exit 1`. The command is not an error.
  Nothing in the tui changes.
* **The documentation**: two paragraphs in "The editor"
  (`docs/configuration.md`, open-in-editor's section): the reload
  when the file changed, the stages and the status line's `reloaded`
  (markdown 5's words), and the GUI-editor and `codeless run` cases.
* **Tests, inside-out.** Nothing pure changes. `codeless-core`, through
  `dispatch` on an in-process `Session::with_config` with no change
  poster (as `codeless run` is), `editor.command` naming a stub by its
  absolute path, `wait_job` for the result, the foreground mutex of
  `crates/codeless-core/tests/user_foreground.rs`: the stub rewrites
  the fixture (a copy of a second fixture over it: a line inserted
  above the position, the anchored lines deleted, the same text) and
  exits as the test says; the test checks `doc.info`'s `revision`,
  `nav.history`'s current entry, and the `doc.reloaded` events from a
  subscription (`events.subscribe` is for sockets; use the bus as
  `crates/codeless-core/tests/reload.rs` does). The binary
  (`crates/codeless/tests/editor_reload.rs`): `serve --headless`,
  `doc.open`, `nav.goto line=`, `codeless ctl user.open_editor
  --wait` with the stub as `EDITOR` and a second connection subscribed
  to `doc.reloaded`, for the watcher-and-command case.

## Adjusted (2026-10-28; superseded 2026-10-31)

The first adjustment put the stat and the reload in the job's
follow-up (`Jobs::after`); a `foreground` program has exited when the
runner returns, so the handler does both and no follow-up is needed.
The rest of what it said is in the refinement above.

## Acceptance criteria

- [ ] Through `dispatch` on a `Session` with no change poster: after a
      stub editor that rewrites the fixture file (a line inserted
      above the position) and exits 0, `user.open_editor`'s job has
      `exit` 0, `doc.info` shows a revision higher than before, one
      `doc.reloaded` was published with `stage` `exact` or `text`, and
      `nav.history`'s current entry is on the same text, one line
      lower.
- [ ] A stub that rewrites the file and exits 1 still gets it reloaded
      (the revision is higher); the result has `exit` 1 and the
      command is not an error.
- [ ] A stub that deletes the anchored lines gets the file reloaded
      and the location found by heading or by line (`stage` `heading`
      or `line`), not an error.
- [ ] A stub that changes nothing (exits without writing) leaves the
      revision as it was, and no `doc.reloaded` is published.
- [ ] A stub that deletes the file leaves the document as it was (the
      revision unchanged, no `doc.reloaded`), and the command is not
      an error.
- [ ] The binary, under `serve --headless` with a stub as `EDITOR`
      that rewrites the file: `codeless ctl user.open_editor --wait`
      returns `exit` 0, `doc.info` shows a higher revision, and a
      second connection subscribed to `doc.reloaded` received at least
      one, the first with `stage` `exact` or `text`.

## Execution notes

* **Crates:** codeless-core.
* **Commands:** changes user.open_editor (the reload after return).
* **Depends on:** open-in-editor (merged). Runs in parallel with
  open-with: it edits `commands/editor.rs` and its own test files
  only, and one section of `docs/configuration.md`.
* **Model:** sonnet.

## As built

* `user.open_editor` takes the file's length and modification time
  before and after `run_composed` and dispatches `doc.reload` when the
  pair differs and the file can still be read (`editor.rs`, `stamp`).
  The reload's result and error are not merged into the job's result.
* Tests: `crates/codeless-core/tests/editor_reload.rs` (five criteria
  through `dispatch`) and `crates/codeless/tests/editor_reload.rs`
  (the binary under `serve --headless`). Documentation: "The editor"
  in `docs/configuration.md`.
