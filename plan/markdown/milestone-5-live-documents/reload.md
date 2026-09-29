# Reload on change

As a reader
I want an open document to reload automatically, debounced, when the
underlying file changes
so that I can watch a file an agent is rewriting without doing
anything myself.

## Refinement

* File watching uses `notify` (already in the approved stack), with
  a debounce window so rapid consecutive writes — an editor's
  atomic-rename save, or an agent rewriting a file line by line —
  coalesce into one reload instead of one per write. Document the
  chosen debounce value (for example 100 ms) when implementing:
  short enough that a reader watching a live rewrite does not feel
  lag, long enough that a multi-write save completes first.
* `doc.reload` (layer 2, a session command, since the document is
  already open) re-parses the file and produces a new revision —
  `Document.revision` increments, per the document model — replacing
  the in-session document. History and marks pointing at the old
  revision are left for the `re-anchor` story to fix up; this story
  only bumps the revision and fires the event.
* Event `doc.reloaded` fires with the new revision after a
  successful reload, following the command API's event-naming
  convention (past tense, same namespace as the command).
* A reload triggered by the watcher and one triggered explicitly via
  `doc.reload` from a script go through the same code path and fire
  the same event, so a script polling `doc.reload` behaves
  identically to an automatic reload.
* Reloading a file that has been deleted and not recreated reports a
  not-found error (code 1001) rather than crashing the session.

## Acceptance criteria

- [ ] Watching an open document and rewriting the underlying file
      causes a `doc.reloaded` event to fire, observed through
      `events.subscribe`.
- [ ] `codeless ctl doc.reload path=FILE`, called directly, re-parses
      the file and returns a document with an incremented `revision`.
- [ ] Three rapid writes to a watched file within the debounce window
      produce exactly one `doc.reloaded` event, not three.
- [ ] Reloading a file that was deleted and not recreated does not
      panic and reports error code 1001.
- [ ] The revision counter strictly increases across repeated
      reloads of the same document.

## Execution notes

* **Crates:** codeless-fs, codeless-markdown, codeless-core,
  codeless-model.
* **Commands:** doc.reload (new); event doc.reloaded (new).
* **Depends on:** markdown/milestone-2.
* **Model:** sonnet.
