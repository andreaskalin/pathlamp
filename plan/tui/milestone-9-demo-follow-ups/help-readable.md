# Help that is not cut off

As a reader
I want to read every help line in full
so that help tells me what a key does, not the first half of it.

## Refinement

* Found on the tui 4 demo (2026-10-10): `f1` opens help as a side
  pane on the left, and `help_pane::draw` cuts every line at the
  pane's width. On a normal terminal no line is readable to its end.
* Andreas: "either a popup, wider pane, or fullscreen."
* **Proposal, for Andreas to confirm before dispatch:** help is a
  generated document shown in the document area, as directories and
  result lists are (`docs/architecture.md`: they are documents so
  that history, marks, search and selection work in them). Lines
  wrap, `/` searches it, and going back in the history returns to the
  place left. A popup would be the first floating widget in the
  client; a wider pane still cuts lines on a narrow terminal.
* The proposal removes `help` from the pane names in
  `docs/command-signatures.md` and changes what `pane.toggle
  name=help` is bound to. **That is a contract change**: the
  orchestrator makes it with Andreas, not the implementing agent. If
  Andreas prefers a pane, the story becomes: the help pane wraps its
  lines and opens at a width that fits them, and no contract changes.
* The content stays generated from `keys.effective` and
  `rpc.discover`, read when help opens.

## Acceptance criteria

- [ ] At 80 columns and at 40, every help line's full text is on
      screen or reachable by scrolling down; none is cut
      (`view.render` holds each binding's whole description).
- [ ] `f1`, `g ?` (vi) and `h`/`H` (less) open help; the same key, or
      going back, returns to the document at the line and top it was
      left at.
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
