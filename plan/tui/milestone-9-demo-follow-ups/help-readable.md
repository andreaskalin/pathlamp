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
* **Contracts are written: `docs/decisions.md`, P43.** `help.open`
  makes the `help` document current (id and path `help:keys`, new
  document kind `help`, ordinary markdown blocks), as
  `search.filter_lines` makes a `results` document. `help` leaves the
  pane names; `help_pane.rs`, the client cursor for it and
  `pane.pick`'s 1002 for `help` go. The profiles bind `f1`, `g ?`
  and `h`/`H` to `help.open`. This story takes `context` and
  `columns` as parameters and ignores `columns` (one column of
  reference; `key-sheet` uses it).
* The content stays generated from `keys.effective` and
  `rpc.discover`, read when help opens. This story keeps today's
  content as the reference; `key-sheet` puts the sheet in front.
* **`q` goes back from help, it does not quit** (Andreas,
  2026-10-10): someone with less habits presses `q` to leave help.
  New key context `help` (P43): in effect while the document area
  shows a `help` document and has focus, falling through to
  `document`. Every profile binds `q` and its help keys there to
  `nav.back`.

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
* **Commands:** help.open (new, P43); `pane.toggle name=help` goes.
* **Depends on:** tui/milestone-4 help.
* **Model:** sonnet.
