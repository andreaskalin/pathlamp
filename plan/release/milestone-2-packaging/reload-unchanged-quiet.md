# A reload that changed nothing says nothing

As a reader on macOS (and anywhere a watcher reports late)
I want no "reloaded" on the status line when the file did not change
so that the status line does not claim a change that did not happen.

## Refinement

* **Found 2026-12-16** by term 5's macos-pty-harness: on macOS,
  `crates/pathlamp-tui/tests/toc.rs` saw "reloaded" right after
  opening a file: FSEvents reported the write made just before the
  watch began, and the reload of the unchanged file announced itself
  (GitHub run 49739070710).
* **Behaviour (default taken by the orchestrator, to reverse if
  Andreas wants):** a reload whose text is byte-for-byte the same as
  the shown one keeps the view, publishes nothing new (as a failed
  reload already publishes nothing) and puts no "reloaded" on the
  status line. A real change is announced as today.
* Cheap check: compare length first, then bytes, or a hash kept from
  the load; a large file must not cost a frame (job rules apply).

## Acceptance criteria

- [ ] `doc.reload` of an unchanged file returns that nothing changed
      (field per `docs/command-signatures.md`; a contract change is
      the orchestrator's), the revision stays, and no "reloaded" is
      shown; a changed file reloads as today. Through dispatch and on
      the virtual client.
- [ ] A watcher event for an unchanged file shows nothing.

## Execution notes

* **Crates:** pathlamp-core (reload), pathlamp-tui (status).
  **Split roles** (P100). **Points:** 3. **Model:** sonnet (writer),
  sonnet (implementer).
