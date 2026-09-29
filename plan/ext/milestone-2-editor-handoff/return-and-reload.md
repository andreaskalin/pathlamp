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

## Acceptance criteria

- [ ] After a stub editor that rewrites the fixture file and exits 0,
      `codeless ctl user.open_editor` returns with the document's
      revision incremented (a reload happened).
- [ ] The location shown after return matches the same anchor (heading
      slug and snippet) as before, on a fixture where a line above the
      original position was inserted.
- [ ] A stub editor that exits 1 still triggers a reload; the message
      shown reports the nonzero exit status.
- [ ] When the anchored text was deleted by the edit, the reader ends
      at the nearest earlier surviving position, not an error.
- [ ] A stub editor that makes no change to the file still triggers a
      reload with no error.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** changes user.open_editor (adds reload-and-return
  behaviour).
* **Depends on:** open-in-editor.
* **Model:** sonnet.
