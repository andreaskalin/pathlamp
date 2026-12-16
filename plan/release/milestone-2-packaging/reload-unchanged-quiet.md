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
  Andreas wants):** an automatic reload (the watcher's, in the viewer)
  where no line differs (`doc.reload` returns no `line`) puts no
  "reloaded" on the status line. The command and its contract are
  unchanged (`docs/command-signatures.md`: the revision rises "also
  for an unchanged file", `line` absent when no line differs); a reload
  the reader asks for (the reload key) still says "reloaded".
  Adjusted before dispatch, 2026-12-16: the first draft changed the
  contract; this keeps it.

## Acceptance criteria

- [x] On the virtual client, an automatic reload of an unchanged file
      shows no "reloaded"; one of a changed file shows it as today; the
      reload key on an unchanged file still shows it.

## Execution notes

* **Crates:** pathlamp-tui (status), maybe pathlamp-core (who asked).
  **Split roles** (P100). **Points:** 2 (3 before the adjustment). **Model:** sonnet (writer),
  sonnet (implementer).

## As built (2026-12-16)

* A defaulted `FrontEnd::unasked` hook (`pathlamp-core` runtime) runs
  before a command posted with no reply (the watcher's reload); the
  viewer marks the reload automatic for that one command (the flag is
  taken by the `refresh` that follows every dispatch). `quiet`: an
  automatic reload, not standard input, with no `line` says nothing.
  Standard input still says "reloaded" as text arrives (its reloads
  never name a line). No contract change.
