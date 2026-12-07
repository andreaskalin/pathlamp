# The late-reply test does not depend on the checkout's path

As a maintainer
I want `a_reply_after_the_deadline_is_discarded_and_never_a_key` to pass
from a checkout under any path
so that a worktree named after a feature does not fail the suite.

## Refinement

* **Found 2026-12-07** by send-adapters-kitty-wezterm, whose worktree
  is `.../send-adapters-kw` on the branch of that name, run from a
  checkout whose path contained "kitty": the test
  `a_reply_after_the_deadline_is_discarded_and_never_a_key`
  (`crates/codeless/tests/query.rs`, ~line 253) failed.
* **Cause (read 2026-12-07).** After the late replies and one `j`, the
  test asserts that the last row of the screen does not contain
  `"kitty"`. The last row is the status line, which shows the path of
  the file being viewed. The file is `prompt.md` under the checkout
  (`file()`, built from `CARGO_MANIFEST_DIR`), so a path with "kitty"
  in it puts the word in the row.
* **What the check means.** The late replies are `VERSION`
  (`ESC P > | kitty(0.35.2) ESC \`), `DA1` and `DA2`. A reply read
  after the deadline must be dropped, not turned into keys or text. The
  `"kitty"` check was to catch the text of the version reply (`kitty(
  0.35.2)`) showing up on screen, as if typed. The `top == 6` check
  beside it already catches replies read as keys (`k`, `i`, `t`,
  digits).
* **Fix:** assert on something that cannot come from the path: the
  version number that only the reply holds, `0.35.2`, which is also a
  fragment of the reply that would show if typed. Better, derive the
  marker from the `VERSION` constant so the two cannot drift, and say in
  a comment what the row is checked for. As an alternative, view a file
  under a fixed scratch name in a temporary directory, so that the path
  is known; the marker is simpler and keeps `file()` as it is.
* **Split roles:** none. It changes one assertion of a test.
  **Points:** 1. **Model:** haiku (mechanical), sonnet if it also
  derives the marker from the constant.

## Acceptance criteria

- [x] The test passes from a checkout whose path contains "kitty" (for
      example a worktree or a copy named `kitty-check`; `CARGO_MANIFEST_DIR`
      then holds it), and from the usual path.
- [x] The assertion looks for text that the reply holds and the path
      cannot, and its message shows the screen.
- [x] It still fails if the late reply were turned into text. Shown
      once, by hand: in a scratch copy, make the reader type the
      version reply's text after the deadline (or feed the same text
      as keys with `send_keys` before the `j`), see the test red on
      this assertion, and revert. Say in "As built" what was done.
- [x] No other test or file changes; `cargo xtask ci` passes.

## Execution notes

* **Files:** `crates/codeless/tests/query.rs` (the test only).
* **Crates:** `codeless`.
* **Depends on:** nothing.

## As built

* **Change.** The late-reply check in
  `a_reply_after_the_deadline_is_discarded_and_never_a_key` now asserts
  that the status row does not contain the version number, `0.35.2`,
  taken from the `VERSION` constant by a small helper `version_number`.
  Before: `!...contains("kitty")`. After: `!...contains(version)`. A
  comment says what the row is checked for.
* **Bug catch, by hand (scratch edit, not committed).** The fixed test
  file was saved, then `harness.send_keys("kitty(0.35.2)")` was added
  after the three late replies and before the `j`, to feed the version
  reply's text as keys. The test went red at the `j` wait ("timed out
  waiting for the j key"), not at the status-row assertion: the typed
  letters changed the view, so the assertion was never reached. So the
  status-row assertion itself was not seen to fail this way. The file
  was then restored from the saved copy.
* **Path independence.** After the commit, a detached worktree named
  `kitty-path-check` was made from the commit (path contains "kitty"),
  and only `a_reply_after_the_deadline_is_discarded_and_never_a_key`
  was run there: `1 passed; 0 failed`. The worktree was removed with
  `git worktree remove --force`.

Verified by the orchestrator (2026-12-07): the query tests and fmt after merging main; the agent's full ci (574 ok). The late reply typed as text is caught by the test (it times out at the `j` step) rather than by the status-row assertion itself.
