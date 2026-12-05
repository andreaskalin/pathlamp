# A large paste does not stall the viewer

As a reader who pastes into a prompt
I want a large paste handled in time proportional to its size
so that the viewer never freezes on it.

## Refinement

* **Found 2026-12-05** (Antigravity review, checked): the input
  decoder (`crates/codeless-term/src/input/decode.rs`) looks for the
  paste's end marker from the paste's start on every chunk that
  arrives (`paste`, `find`), and drains the buffer after each token.
  A paste of up to `MAX_PASTE` (16 MiB) arriving in 4 KiB chunks scans
  quadratically, far past a frame (hard rule: nothing blocks the main
  loop for longer than a frame).
* The decoder remembers how far it has scanned for the end marker
  (backing up by the marker's length less one) and keeps a read
  position, compacting the buffer now and then instead of draining
  per token.
* **Split roles:** none (no sanitising; the decoded text is unchanged).
  **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] A 16 MiB paste fed in 4 KiB chunks decodes to the same token as
      today within a bound loose enough for a debug build on a loaded
      machine (a test that fails today), including an end marker split
      across two chunks.
- [ ] The decoder's existing tests and property tests pass unchanged.

## Execution notes

* **Files:** `crates/codeless-term/src/input/decode.rs`, tests.
