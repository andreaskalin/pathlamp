# Escape does not open a file again that was closed

As a reader
I want Escape to leave the prompt and nothing more
so that a file someone closed stays closed.

## Refinement

* **Decided (P106, 2026-12-23).** At f5, open `:`, a script runs
  `doc.close f5`, Escape: today f5 is opened again at its line.
* `prompt.abort` in `crates/pathlamp-tui/src/prompt.rs`: it goes to the held
  history entry (history-corners-review). It may go there only when the
  document the prompt was opened in is still open.
* A document closed and opened again meanwhile is open: Escape goes back.
* Tests of history-closed-corners and history-corners-review may pin the old
  behaviour for a file: the writer changes those, with this story named.

## Acceptance criteria

- [ ] After the steps above Escape leaves the place shown as it is, in the
      command prompt and the file finder; `nav.back` opens f5 at its line.
- [ ] The same when a script closed the file and then jumped elsewhere.
- [ ] With the file still open, Escape goes back to where the prompt was
      opened, also after a script's jump.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.
