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
* **Split roles:** yes (sanitising). **Points:** 3. **Model:** opus for
  the tests, sonnet for the implementation.

## Acceptance criteria

- [ ] A file name, a search result line, a status message and a help
      key holding ESC, U+202E and U+E0041 show as `sanitise_line`
      shows them, each through the command or render that shows it.
- [ ] `wire::encode` of a string holding U+E0041 writes `1`'s
      escape, never the raw character.
- [ ] No hand-written list of unsafe characters is left outside
      `codeless-text` and `codeless-term` (a grep in the review).

## Execution notes

* **Files:** `crates/codeless-text/src/sanitise.rs`, the seven places
  above, tests.
* **Before** tui 12's dir-entry-roles (both change `display_line`).
