# Help that is not cut off

As a reader
I want to read every help line in full
so that help tells me what a key does, not the first half of it.

## Refinement

* Found on the tui 4 demo (2026-10-10): `f1` opens help as a side
  pane on the left, and `help_pane::draw` cuts every line at the
  pane's width. On a normal terminal no line is readable to its end.
* Andreas: "either a popup, wider pane, or fullscreen."
* **Decided by Andreas (2026-10-10): a document, no popup.** Help is a
  generated document shown in the document area, as directories and
  result lists are (`docs/architecture.md`: they are documents so
  that history, marks, search and selection work in them). Lines
  wrap, `/` searches it, and going back in the history returns to the
  place left. A popup would be the first floating widget in the
  client; a wider pane still cuts lines on a narrow terminal.
* The proposal removes `help` from the pane names in
  `docs/command-signatures.md` and changes what `pane.toggle
  name=help` is bound to. **That is a contract change**: the
  orchestrator makes it before dispatch (Andreas has agreed), not the
  implementing agent.
* The content stays generated from `keys.effective` and
  `rpc.discover`, read when help opens. This story keeps today's
  content as the reference; `key-sheet` puts the sheet in front.
* **`q` goes back from help, it does not quit** (Andreas,
  2026-10-10): someone with less habits presses `q` to leave help.
  The help key does the same. How `q` is rebound while help shows (a
  `help` key context over `document`, most likely) is settled by the
  orchestrator before dispatch; a new key context is a contract
  change, agreed in substance by Andreas.

## Acceptance criteria

- [ ] At 80 columns and at 40, every help line's full text is on
      screen or reachable by scrolling down; none is cut
      (`view.render` holds each binding's whole description).
- [ ] `f1`, `g ?` (vi) and `h`/`H` (less) open help; the same key,
      `q`, or going back returns to the document at the line and top
      it was left at. `q` there does not end the session; a second
      `q` does.
- [ ] Search (`/`) finds a command name in the help.
- [ ] `keys.lint` is clean; the help tests of tui 4 are updated, not
      deleted.

## Execution notes

* **Crates:** codeless-tui, codeless-keymap (profile data); with the
  proposal, codeless-core for the generated document.
* **Commands:** `pane.toggle name=help` (changed or replaced; see the
  refinement).
* **Depends on:** tui/milestone-4 help.
* **Model:** sonnet.
