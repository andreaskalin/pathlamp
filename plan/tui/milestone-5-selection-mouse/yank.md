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

* **Sanitising (orchestrator, 2026-10-10; split roles for this
  story).** `select-mode` left `sel.get`'s text as the raw source
  slice: a control character in the file is returned as it is. Text
  that goes to a clipboard is pasted into shells and editors, so it
  is sanitised like everything else that leaves a document: `sel.get`
  and every `sel.yank` target return and copy what `doc.text
  range=…` returns for the range (the client dispatches `doc.text`;
  `codeless-tui` gains no dependency on `codeless-text`). Line ends
  and tabs stay; escape, the other C0 and C1 controls and what
  `doc.text` already replaces do not reach the clipboard.
* After a yank of the selection the selection ends (as vi's `y`
  does), and the message line says how much was copied, or shows
  `clip.copy`'s refusal.
* `sel.yank` is a client command like the other `sel.*`
  (`crates/codeless-tui/src/selection.rs`), not a core handler: the
  selection is view state.

* **As built (2026-10-10; split roles):** `sel.yank` is in
  `crates/codeless-tui/src/yank.rs`. One function turns a target into
  text, one check passes or refuses it, and only checked text can be
  handed to `clip.copy`. Selection and line come from `doc.text` of a
  source range. A link target or a location holding a control, bidi
  or line-end character is **refused** (1003 `sel.unsafe_text`, the
  message names the code point), not cleaned: a cleaned path names
  another file. A file link yields the path `nav.follow` would report,
  with `:LINE` when the link carries one; an external link its URL;
  nothing is followed. Only a successful yank of the selection ends
  it. There is no key for `target=link`.

## Acceptance criteria

- [x] `dispatch("sel.yank", {target:"selection"})` with an active
      three-word selection calls `clip.copy` with exactly that text.
- [x] `dispatch("sel.yank", {target:"line"})` with no selection copies
      the current line's text with no gutter or line-number prefix.
- [x] `dispatch("sel.yank", {target:"link"})` with a link focused
      copies that link's resolved target, not its display text.
- [x] `dispatch("sel.yank", {target:"location"})` copies
      `<path>:<line>` matching the currently open document and cursor
      line.
- [x] `dispatch("sel.yank", {target:"selection"})` with no selection
      active returns error 1002 rather than copying an empty string.
- [x] From a file holding ESC, BEL, C1 controls and a bidi override
      inside the selected range, `sel.get`'s text and the text every
      `sel.yank` target hands to `clip.copy` hold none of them, and
      equal `doc.text` of the same range.
- [x] After `sel.yank target=selection` no selection is active.

## Execution notes

* **Crates:** codeless-core (`sel.yank` handler, calling `clip.copy`).
* **Commands:** sel.yank.
* **Depends on:** select-mode; term/milestone-3 (clip.copy).
* **Model:** sonnet (split roles: sanitising).
