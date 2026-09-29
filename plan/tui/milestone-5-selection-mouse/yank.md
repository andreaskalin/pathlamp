# Yank

As a keyboard user
I want one key to copy the selection, or the current line, or a link's
target, or my current location as `path:line`
so that I can get useful text out of codeless even when nothing is
selected.

## Refinement

* One new command, `sel.yank target=selection|line|link|location`,
  resolves the requested text and hands it to `clip.copy`
  (`term/milestone-3`, already catalogued). `codeless-command-api.md`'s
  initial `sel` catalogue lists only `start`, `extend`, `get`, `set`,
  `clear`; `yank` is this story's addition within the `sel` namespace
  this track already owns, not a new namespace.
* `target=selection` requires an active selection (`sel.get`); with
  none, it is error 1002, same as `sel.get`'s own behaviour.
* `target=line` copies the current line's text, gutter and frame
  excluded by the same position-map rule as selection, with no
  selection required.
* `target=link` copies the focused link's resolved target path (and
  line, if the link carries one) as plain text — useful for handing a
  reference to another program without following it.
* `target=location` copies the current document's path and line as
  `path:line`, the format the project root section of
  `docs/architecture.md` and `nav`'s link resolution both use for
  targets, so it can be pasted straight back into a link or a command.
* The resolved text goes through `clip.copy`'s existing size cap and
  policy (`term/milestone-3`); this story does not duplicate that
  logic, only decides what text to send.

## Acceptance criteria

- [ ] `dispatch("sel.yank", {target:"selection"})` with an active
      three-word selection calls `clip.copy` with exactly that text.
- [ ] `dispatch("sel.yank", {target:"line"})` with no selection copies
      the current line's text with no gutter or line-number prefix.
- [ ] `dispatch("sel.yank", {target:"link"})` with a link focused
      copies that link's resolved target, not its display text.
- [ ] `dispatch("sel.yank", {target:"location"})` copies
      `<path>:<line>` matching the currently open document and cursor
      line.
- [ ] `dispatch("sel.yank", {target:"selection"})` with no selection
      active returns error 1002 rather than copying an empty string.

## Execution notes

* **Crates:** codeless-core (`sel.yank` handler, calling `clip.copy`).
* **Commands:** sel.yank.
* **Depends on:** select-mode; term/milestone-3 (clip.copy).
* **Model:** sonnet.
