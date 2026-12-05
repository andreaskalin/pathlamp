# One rule for text shown on one row

As a maintainer
I want every place that shows file-derived text on one row to use one
function
so that a character `sanitise` learns to replace is replaced
everywhere.

## Refinement

* **Found 2026-12-05** (Antigravity review, checked; HANDOFF's "known,
  not yet a story" item on tag characters). Four places replace
  control characters by hand and then call `sanitise`
  (`codeless-nav/src/directory.rs` `display_line`, twice;
  `codeless-core/src/commands/search.rs` `flat`;
  `codeless-core/src/help/…` `code`), and three keep their own list of
  unsafe characters without the tag characters (`codeless-tui/src/
  status.rs` `clean`, which also cleans the breadcrumbs bar's file
  name and heading (found again by tui 12's pane-rows: U+E0041 reaches
  the bar raw), `external.rs`; `codeless-core/src/wire.rs` `encode`, which
  escapes C1 and bidi controls but not tags). The toc and history are
  pane-rows' (tui 12).
* `codeless-text` gains `sanitise_line` (control characters to U+FFFD,
  then `sanitise`) and `is_unsafe(char)` (what `sanitise` replaces,
  plus control characters). The seven places use them; `wire::encode`
  escapes every `is_unsafe` character that is not already escaped.
* **Adjusted 2026-12-05 (orchestrator, after the red tests).** Two
  rules, both in `codeless-text`: `is_unsafe` / `sanitise_line` for
  text shown on a row (the bidi marks LRM, RLM and ALM, U+200E, U+200F,
  U+061C, pass, as `sanitise` lets them); and a stricter
  `is_unsafe_in_url(char)` for a URL that `external.rs` opens or
  copies: `is_unsafe` plus those three marks, so a URL holding one is
  still refused (security first: an invisible mark in a URL is a
  spoofing sign; today's behaviour and its tests stay). The frozen
  oracle under `codeless-tui/src/window_tests/oracle/` keeps its copies
  (it is frozen on purpose). `help/sheet.rs` `literal` replaces control
  characters by hand too; it uses `sanitise_line` as well.
* **Split roles:** yes (sanitising). **Points:** 3. **Model:** opus for
  the tests, sonnet for the implementation.

## Acceptance criteria

- [x] A file name, a search result line, a status message and a help
      key holding ESC, U+202E and U+E0041 show as `sanitise_line`
      shows them, each through the command or render that shows it.
- [x] `wire::encode` of a string holding U+E0041 writes `1`'s
      escape, never the raw character.
- [x] No hand-written list of unsafe characters is left outside
      `codeless-text` and `codeless-term` (a grep in the review).
      Checked 2026-12-05: none, except the frozen oracle (on purpose)
      and the clipboard's own rule in `yank.rs`, which is
      yank-tag-characters.

## Execution notes

* **Files:** `crates/codeless-text/src/sanitise.rs`, the seven places
  above, tests.
* **Before** tui 12's dir-entry-roles (both change `display_line`).

## As built

* `codeless-text`: `sanitise_line`, `is_unsafe` (control characters plus
  what `sanitise` replaces) and `is_unsafe_in_url` (`is_unsafe` plus
  LRM, RLM, ALM), exported from the crate root.
* The seven places use them: `display_line` (name and error message),
  search `flat`, help `code` and sheet `literal`, status `clean`
  (status line and breadcrumbs bar), `external.rs` `vet` (with
  `is_unsafe_in_url`, so a URL with a bidi mark is still refused and
  shown with U+FFFD), and `wire::encode` (every `is_unsafe` character as
  `\u`, a surrogate pair above the BMP). `codeless-tui` now depends on
  `codeless-text`.
* Left on purpose: the frozen oracle; the toc and history (pane-rows,
  tui 12); and `codeless-tui/src/yank.rs` `forbidden`, which has its own
  list (without tag characters) and was not among the seven: a finding
  for the orchestrator.
