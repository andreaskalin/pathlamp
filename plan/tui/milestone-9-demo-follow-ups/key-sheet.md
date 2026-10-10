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
* **Width belongs to the client.** The core gives the sheet as
  groups of entries; the layout flows the groups into as many
  columns as fit, three at 80 columns, one at 40. How the document
  model carries that (a table per width class, or a block the layout
  flows) is settled by the orchestrator before dispatch: check
  `view.render` at 40 columns first. If it needs a new block kind in
  the document model, that is a contract change for Andreas.
* When the entries outgrow one screen, whole groups are shown in
  group order up to a budget of entries, and the first line says the
  rest is below. User bindings are never cut.
* From the dir pane, help first returns focus to the document as
  `esc` does (P29), then opens.

## Acceptance criteria

- [ ] In the vi profile at 80x24, `f1` on a document shows every
      group of the document context on the first screen, each entry
      with its key and label (`view.render`).
- [ ] At 40 columns no entry is cut; the sheet is longer, not wider.
- [ ] `f1` with the toc focused lists the toc's keys first; the
      heading names `toc` and `vi`.
- [ ] After `keys.bind` of `search.next` to another key, the sheet
      shows the new key; after `keys.unbind`, no entry.
- [ ] In the less profile the sheet has no panes group and names
      `less`.
- [ ] Paging down from the sheet reaches the reference; `/` finds a
      label on the sheet and a command name in the reference.

## Execution notes

* **Crates:** codeless-core (the generated document), codeless-layout
  if groups are flowed there, codeless-tui.
* **Commands:** the help command of `help-readable`; no new one.
* **Depends on:** help-readable, key-labels.
* **Model:** opus.
