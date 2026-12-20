# Enter in the history pane after another file was opened goes to the entry chosen

As a reader
I want the history pane to go where it says
so that a file opened meanwhile does not end the program or show the wrong one.

## Refinement

* **Found 2026-12-20** by the review of pane-close-place; older, on `main`.
* Open the history pane, `doc.open` another file, press Enter: the
  `debug_assert_eq!` at `crates/pathlamp-core/src/commands/open.rs`, about
  line 484, fails and a debug build ends: `doc.open` adds no history entry,
  so the current entry is not of the current document. A release build has
  no such check; what it does then is not known.
* It ended 74 of 1500 random runs.

## Acceptance criteria

- [ ] In that case Enter goes to the entry the cursor is on, in a debug and
      a release build, and `nav.back` from there returns to the file that
      was shown.
- [ ] A property: opening, jumping and going through the history in any
      order never breaks the assertion.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). If the
  right answer is that `doc.open` adds an entry, that is a contract
  question: report it first.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
