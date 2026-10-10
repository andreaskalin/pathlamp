# The help opens on a one-screen key sheet

As a first-time or casual user with vi or emacs habits
I want one key that shows the keys for moving, searching and the
panes on one screen
so that I find the key I need without reading a reference.

## Refinement

* Andreas (2026-10-10): "What I need is a quick glance to find the
  most common commands for navigation, search and panes. If I need
  more, I could open reference from quick help with another key."
  The one-line hint bar is dropped: fifty bindings do not fit a line,
  and zellij's bar works because its modes are hierarchical.
* The help document (`help-readable`) starts with the sheet: the
  bindings in effect grouped by `group` in the table's group order
  (`key-labels`), one row per command string with its first key and
  its label. Aliases are in the reference that follows. The
  reference is the "more": `space` pages into it, `/` searches it.
* The sheet's heading names the key context help was opened from
  and the active profiles. Opened from the toc, dir or results
  context, that context's keys come first, then the document's.
* Built from `keys.effective` when help opens: a rebound key moves,
  an unbound command is not listed, a user binding without a label
  is listed under "other" with the command's summary. A group with
  no entry (panes in the less profile) is omitted.
* **Width belongs to the client** (P43). `help.open columns=N` lays
  the groups N side by side, as one markdown table of N pairs of
  columns (key, label), group names as strong cells; `columns=1` is
  a plain two-column table. The client picks N from its width (one
  per 26 columns, at most 4: three at 80, one at 40) and opens help
  again when a resize changes N. No new block kind.
* When the entries outgrow one screen, whole groups are shown in
  group order up to a budget of entries, and the first line says the
  rest is below. User bindings are never cut.
* From the dir pane, help first returns focus to the document as
  `esc` does (P29), then opens.
* Left by `help-readable` (its report, 2026-10-10), for this story:
  * `help.open` while the help is current replaces it in place and
    adds no history entry, so one `q` still leaves after a resize
    reopened it, and the reading position in the help is kept.
  * From the dir pane today: `f1` shows help and `q` returns, but the
    area then still shows the help while the dir pane has focus. The
    rule above fixes it.
  * `q` in a help with nothing to go back to (opened through `ctl`
    with no document) fails with `nav.no_history`; there it closes
    the session.
  * The seam: `help::reference(&sections)` gives the reference and
    the command prepends `# Keys`; the sheet goes between. `columns`
    is parsed and validated already.

* **As built (2026-10-10), for the demo:** the vi sheet fits 80x24
  exactly, with no row to spare; one more binding or a longer label
  and the budget moves whole groups to the reference. The emacs sheet
  does not fit one screen at 80x24 (`backspace` widens a key column):
  it scrolls, nothing is cut. From the toc and dir contexts the sheet
  is over budget and Session (`quit`, `help`) is only in the
  reference. The client asks for the help again at its own column
  count even when a command gave `columns`, so every `f1` generates
  it twice. **Not done:** `q` in a help with nothing to go back to
  still fails with `nav.no_history`; no option within the contracts
  (a binding cannot run two commands, and `nav.back` may not change
  silently). It needs a command meaning "leave this document, or the
  session if it is the last", which is a contract addition for
  Andreas.

## Acceptance criteria

- [x] In the vi profile at 80x24, `f1` on a document shows every
      group of the document context on the first screen, each entry
      with its key and label (`view.render`).
- [x] `codeless run help.open columns=3` and `columns=1` hold the
      same entries in the same group order.
- [x] At 40 columns the viewer asks for one column and no entry is
      cut; widening to 80 shows three.
- [x] `f1` with the toc focused lists the toc's keys first; the
      heading names `toc` and `vi`.
- [x] After `keys.bind` of `search.next` to another key, the sheet
      shows the new key; after `keys.unbind`, no entry.
- [x] In the less profile the sheet has no panes group and names
      `less`.
- [x] `help.open` in the help adds no history entry: after a resize
      from 80 to 40 columns one `q` returns to the document.
- [x] `f1` from the focused dir pane, then `q`, shows the directory
      again with the dir pane as it was.
- [x] Paging down from the sheet reaches the reference; `/` finds a
      label on the sheet and a command name in the reference.

## Execution notes

* **Crates:** codeless-core (the generated document), codeless-layout
  if groups are flowed there, codeless-tui.
* **Commands:** help.open (`columns` takes effect).
* **Depends on:** help-readable, key-labels.
* **Model:** opus.
