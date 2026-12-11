# A paste too long for the decoder is said, not lost

As a reader who pastes a very large text
I want to be told that it was too long
so that a paste never disappears without a word.

## Refinement

* **Found 2026-12-11** by the review of paste-into-prompt: the
  decoder caps a paste at 16 MiB (`MAX_PASTE`,
  `crates/codeless-term/src/input/decode.rs`) and skips a longer one to
  its end marker, so the tui never hears of it; a paste between 64 KiB
  and 16 MiB says "paste cut to 64 KiB".
* **The fix, to choose after reading the decoder:** either the decoder
  keeps the first 64 KiB of any paste and skips the rest, marking it
  cut (which also removes the 16 MiB buffer), or it emits a paste
  token flagged too long. Either way the status line says the paste
  was cut. The decoder stays linear (paste-scan-linear's property).
* Touches the terminal input decoder: **split roles** (one agent writes
  the `red:` tests, a second implements).
  **Points:** 2. **Model:** opus.

## Acceptance criteria

- [ ] A bracketed paste over 16 MiB with a prompt open puts its first
      64 KiB in the prompt (or nothing) and the status line says it
      was cut (red before the fix).
- [ ] The decoder's memory for one paste is bounded by the prompt's
      limit, not 16 MiB, if the first option is chosen; its property
      tests still pass.

## Execution notes

* **Files:** `crates/codeless-term/src/input/decode.rs`,
  `crates/codeless-tui/src/input.rs`, `prompt.rs`; tests in
  `crates/codeless-term/tests/` and `crates/codeless-tui/tests/`.
* **Depends on:** paste-into-prompt.
