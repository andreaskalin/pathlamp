# A paste whose start marker arrives in two reads is never typed as keys

As a reader pasting into the viewer over a slow link
I want a paste to stay a paste however the terminal's bytes arrive
so that its text never runs as key bindings.

## Refinement

* **Found 2026-12-11** by the review of paste-too-long-said (not
  caused by it): if the start marker of a bracketed paste is split
  across reads with a gap longer than the ESC timeout (`ESC[20`, then
  `0~` later, as over ssh, mosh or et), the decoder's `flush` treats
  the held `ESC[20` as an incomplete sequence and skips it as a CSI
  tail, and the paste's body is then decoded as keys: its letters run
  as bindings, a line break as Enter.
* **The fix, to choose after reading `crates/codeless-term/src/input/decode.rs`
  (`flush`, `pending`, the CSI tail skip):** a held prefix of the paste
  start marker (`ESC [ 2`, `ESC [ 2 0`, `ESC [ 2 0 0`) is not flushed
  by the ESC timeout, or is flushed in a way that lets a following
  `0~`/`~` still start a paste. A lone ESC typed by the reader must
  still act after the timeout (Escape closes a prompt).
* Touches the terminal input decoder: **split roles** (one agent writes
  the `red:` tests, a second implements). **Points:** 2. **Model:**
  opus.

## Acceptance criteria

- [x] `ESC[20`, a timeout flush, then `0~hello ESC[201~`: one paste
      token `hello`, no key (red before the fix); the same for every
      split point of the start marker.
- [x] A lone ESC followed by the timeout is still the Escape key; the
      decoder's split-invariance property still passes.

## Execution notes

* **Files:** `crates/codeless-term/src/input/decode.rs`; tests in
  `crates/codeless-term/tests/input.rs`.
* **Depends on:** paste-too-long-said.

## As built

* `Skip::PasteStart(n)` in `crates/codeless-term/src/input/decode.rs`:
  a flush that finds `ESC [` up to `ESC [ 2 0 0` held drops it, returns
  `Token::Ignored` and remembers how many bytes. If the next bytes
  complete the start marker, the remembered bytes are put back and
  the paste decodes as if unsplit; a further timeout during the rest
  adds to what is remembered. Otherwise a flushed `ESC [` alone is
  nothing (no longer Alt-[) and what follows is decoded; a longer
  start is an incomplete CSI, its tail dropped as before. While only
  the remembered start is held, `pending()` is `Nothing`, so the
  reader waits without a timeout.
* Known edge, accepted: after a flushed `ESC [`, a digit `2` typed
  alone and given up on by a second timeout is taken as more of the
  marker and dropped, with a key after it. Before this story the same
  keys typed quickly were dropped as a CSI too.
