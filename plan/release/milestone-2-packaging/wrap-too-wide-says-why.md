# The wrap key says why a table too wide does not wrap

As a reader in front of a table wider than the terminal
I want `W` to tell me why the table did not wrap, and what shows its
rows instead
so that I do not press a key that seems to do nothing.

## Refinement

* **Found 2026-12-09** by Andreas, on a markdown table of ten columns
  in a terminal about 106 columns wide: `W` (`view.wrap`, base
  profile, `document` context) changed nothing and said nothing.
  Reproduced headless with the release binary of 2026-12-08 and with
  the code of 2026-12-09; not a regression.
* **Why it does not wrap** is designed. The layout shrinks and wraps a
  table only when its columns' minimum widths (each column's longest
  word, clamped to 8..20) plus the separators fit the width
  (`crates/codeless-layout/src/table.rs`, the cascade and `shrink()`,
  which returns `None` otherwise); such a table scrolls, and
  `BlockMode::Wrap` only overrides the fallback for rows that become
  too tall. `docs/commands.md` (`view.wrap`) says so: "a table whose
  columns cannot meet their minimum widths scrolls even when asked to
  wrap". The story that built the key,
  [wrap-toggle](../../tui/milestone-6-wide-content/wrap-toggle.md)
  (tui 6), put changing the minimum widths out of scope, and so does
  this one.
* **What is missing** is the word to the reader:
  `crates/codeless-tui/src/wrap.rs` returns `{"enabled":false,
  "kind":"table"}` and no message.
* **Decided by Andreas, 2026-12-09:** `W` says why and points to the
  record view. The message line says, for example, "table too wide to
  wrap at 106 columns — x shows a row as a record; , and . scroll",
  and `view.wrap`'s result says why in a `reason` (for example
  `too_wide`).
* **The keys in the message come from the keymap,** not from the text:
  the keys the active profile binds in the context in effect to
  `view.record` and to `view.hscroll` left and right, as the key sheet
  finds them. A command with no key there is named by its command, or
  its part of the message is left out; the story's plan chooses and
  says which.
* The message is shown when wrapping was asked for and refused: with
  `enabled=true`, or with `enabled` omitted where the flip would have
  turned wrapping on. Turning wrapping off, a table that does wrap, a
  code block and the document give no `reason` and no message.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] `view.wrap enabled=true` with the cursor in a table whose
      columns' minimum widths do not fit the width returns `enabled`
      false and `reason` `too_wide`; `view.wrap` without `enabled`
      there does the same.
- [x] In the same place the message line names the width and the keys
      of `view.record` and of `view.hscroll` in both directions, as
      the active profile binds them (base profile: `x`, `,` and `.`).
- [x] With `x` bound to another key by `keys.bind`, the message names
      that key; with `view.record` unbound, the message is as the
      story's plan decided and names no key that does nothing.
- [x] A table that wraps, `view.wrap enabled=false`, a code block and
      the whole document return no `reason` and show no such message.
- [x] `keys.feed keys=W` gives the same result and message as the
      command.
- [x] `docs/commands.md` (generated) describes `reason`.

## Execution notes

* **Crates:** codeless-tui (`wrap.rs`, the message line), with
  codeless-layout only read: the stage a table ended in says whether
  it was too wide (`TableStage`); no change to the cascade.
* **Contract:** the row `view.wrap` in `docs/command-signatures.md`
  gains `reason?` in its result. The orchestrator edits it before
  dispatch.
* **Depends on:** nothing. Independent of
  [record-row-step](record-row-step.md).

## As built

* 2026-12-09, branch wrap-too-wide-says-why (sonnet). `view.wrap`
  (`crates/codeless-tui/src/wrap.rs`) returns `reason: "too_wide"`
  when wrapping was asked for (`enabled=true`, or a flip that would
  turn it on) and the table still scrolls, and sets the message line:
  "table too wide to wrap at <width> columns — x shows a row as a
  record; , and . scroll", the width the layout used, the keys read
  from `keys.effective` in the `document` context (the command is
  registered with its context for that): a key bound to `view.record`
  or to `view.hscroll` by the sign of its count; an unbound command's
  part is left out. No reason and no message for a code block, the
  document, `enabled=false` or a table that wraps.
* Tests in `crates/codeless-tui/tests/wrap_too_wide.rs` on a 160-column
  virtual client. `cargo xtask ci`, clippy without default features,
  `cargo xtask red` (1 of 1), by the orchestrator. The agent's own
  second ci run hit a full disk (os error 28), not a code failure.
