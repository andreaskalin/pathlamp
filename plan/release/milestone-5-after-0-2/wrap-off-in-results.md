# A list of results can be shown without wrapping

As a reader of a long list of results
I want `view.wrap` to cut its long rows
so that I see one row for each result.

## Refinement

* **Found 2026-12-26** in the tests of empty-entry-opens; older. On a results document
  `view.wrap enabled=false` answers `kind: document, enabled: false`, and the rows wrap as before.
* Settled by the orchestrator, as `less -S` has it: the command works, as it does in a source or
  text document, with sideways scrolling. The option `view.wrap` stays for source and text, as
  `docs/command-signatures.md` says; a list starts wrapped.
* A list in a pane, and the cursor, the focus, hints, clicks and an empty entry's one cell when
  rows are cut, are to be tried.

## Acceptance criteria

- [ ] After `view.wrap enabled=false` in a results document each entry is one row, `view.hscroll`
      shows the rest, and a second `view.wrap` wraps again.
- [ ] `enabled` in the answer is what is shown.
- [ ] An entry is followed, stepped to, clicked and hinted as when it wraps.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-layout. **Split roles** (P100). After
  empty-entry-opens.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
