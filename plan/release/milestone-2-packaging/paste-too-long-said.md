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

- [x] A bracketed paste over 16 MiB with a prompt open puts its first
      64 KiB in the prompt (or nothing) and the status line says it
      was cut (red before the fix).
- [x] The decoder's memory for one paste is bounded by the prompt's
      limit, not 16 MiB, if the first option is chosen; its property
      tests still pass.

## As built

* The first option. `Decoder` (`crates/codeless-term/src/input/decode.rs`)
  keeps up to `PASTE_LIMIT` (64 KiB, equal to
  `codeless_text::PASTE_LIMIT`) of a paste's text; `MAX_PASTE` (16 MiB)
  is gone. Once more than the limit plus 5 bytes (a possible split end
  marker) is held without the end marker, it gives out
  `Token::PasteCut` with the first bytes up to the limit, backed off to
  a character boundary (`cut`), and skips the rest to the end marker as
  before; a paste over the limit whose end marker is already there is
  cut the same way. The paste branch of `finish` (CSI `200~`) was dead
  and is removed. `held_bytes` is the buffer's length.
* `Input::PasteCut` (codeless-term) → `runtime::Event::PasteCut`
  (codeless-core) → `FrontEnd::paste_cut`, defaulting to `paste`; the
  tui's `Client` overrides it and `prompt::paste` takes a `cut` flag,
  so the status line says "paste cut to 64 KiB" even when `paste_line`
  does not cut. No command or result field changed.
* Tests beyond the red commits: `crates/codeless-core/tests/runtime_paste_cut.rs`
  (a cut paste reaches `paste_cut`; the default takes it as a paste)
  and `g_then_a_cut_paste_then_g_is_not_g_g` in
  `crates/codeless-tui/tests/paste_breaks_key_sequence.rs`.

## Execution notes

* **Files:** `crates/codeless-term/src/input/decode.rs`,
  `crates/codeless-tui/src/input.rs`, `prompt.rs`; tests in
  `crates/codeless-term/tests/` and `crates/codeless-tui/tests/`.
* **Depends on:** paste-into-prompt.
