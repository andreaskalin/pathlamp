# A sequence split after ESC [ is never typed, and a paste start given up on expires

As a reader over ssh, mosh or et
I want a reply, a mouse report or an arrow key split across reads
never to arrive as typed keys, and typing never to be swallowed
so that the viewer does only what I type.

## Refinement

* **Found 2026-12-12** by the review of the day's merges, in
  [paste-start-split](paste-start-split.md) (merged that day), both
  confirmed with scratch tests:
  * **A regression:** `flush` turns a held `ESC [` into
    `Skip::PasteStart(2)`; in `paste_start`
    (`crates/codeless-term/src/input/decode.rs`) any next byte other
    than `2` fails `given_up + matched > 2`, so the skip is dropped and
    the bytes are decoded as keys. `ESC [` | `<0;5;5M` (an SGR mouse
    report) gives the keys `< 0 ; 5 ; 5 M`; `ESC [` | `?62;c` (a DA1
    reply) gives `? 6 2 ; c`, `?` opening the backward search; `ESC [`
    | `A` (Up) gives Shift-A. Before, a given-up `ESC [` became a
    `CsiTail` and its tail was dropped. Splits after three or more
    bytes are dropped correctly.
  * **No expiry:** `pending()` is `Nothing` while only the given-up
    start is held, so nothing ends the state. After a lone `ESC [`
    (Esc then `[` quickly), a following `2` is held, and `2` `j` is
    dropped as a CSI tail: a count (`20j`, `2G`) is lost. Typing `2`,
    `0`, `0`, `~` each after a timeout completes the marker and starts
    a paste that every later key goes into (`q` and Ctrl-C too): cut
    at the limit, then skipped to an end marker that never comes, so
    the viewer takes no keys.
* **The fix, as the review proposed:** after a given-up `ESC [`, a
  next byte that does not continue the marker and is a CSI parameter,
  intermediate or final byte (0x20-0x7e) starts a `CsiTail` skip as
  before; only another byte (or none) is decoded. And the given-up
  state expires: it holds only for the bytes of the next read, or
  until the next timeout flush, whichever comes first.
* **Split roles: yes** (the terminal input decoder). **Points:** 2.
  **Model:** opus.

## Acceptance criteria

- [x] `ESC [`, a timeout flush, then `<0;5;5M`, `?62;c` or `A`: no key
      (red before the fix); the paste split tests of paste-start-split
      still pass.
- [x] After a given-up `ESC [` (or `ESC [ 2`), a timeout flush with
      nothing completed ends the state: `2`, `j` typed afterwards are
      the keys `2` and `j`; `2`, `0`, `0`, `~` typed each after a
      timeout are four keys, never a paste.
- [x] Property: for any split of a reply, a mouse report or a CSI key
      with a timeout flush at the split, no `Token::Key` comes out of
      the sequence's bytes; the decoder's split-invariance property
      still passes.

## Execution notes

* **Files:** `crates/codeless-term/src/input/decode.rs`; tests in
  `crates/codeless-term/tests/input.rs`.
* **Depends on:** paste-start-split (merged).

## As built

* In `crates/codeless-term/src/input/decode.rs`, `paste_start`: after a
  given-up start, bytes that do not continue the marker start a
  `CsiTail` skip when the start was longer than `ESC [`, when some of
  them continued it, or when the first that does not is 0x20 to 0x7e;
  only after `ESC [` alone, with a first byte outside that range (an
  `ESC`, a control byte, a non-ASCII byte), are they decoded as keys.
* `pending()` is `Sequence` while `Skip::PasteStart` holds, with or
  without bytes held, so the reader waits with its timeout. A `flush`
  with nothing held ends the state and returns `Token::Ignored`; a
  `flush` with a further part of the marker held still adds it to what
  is remembered, as before. So the state lasts until the next read
  that does not continue the marker, or the next timeout with nothing
  held, whichever comes first.
* The module documentation of `decode.rs` and the doc comments of
  `flush` and `Skip::PasteStart` say so.
* Known edge, kept from paste-start-split: after a flushed `ESC [`, a
  `2` typed alone and given up on by a second timeout is dropped as
  more of the marker; the third timeout then ends the state.
