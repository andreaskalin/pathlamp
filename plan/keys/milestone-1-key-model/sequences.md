# Key sequences and counts

As a keyboard user
I want to type multi-key sequences and numeric counts and have them
resolve correctly, including waiting out a timeout when a prefix is
itself a complete binding
so that `g g`, `5 j` and an unbound `g` all behave the way a vi or
emacs user expects.

## Refinement

* A trie of `Key → (command template | continue)` per context: each
  edge is a canonical `Key` from the `notation` story; a node may
  carry a bound command, continue as a prefix, or both.
* A run of digit keys before a sequence, not starting with `0` (so `0`
  stays available as an ordinary binding), is captured as
  `count: Option<u32>` and merged into the resolved command's
  parameters as `count`, e.g. `5 j` resolves to the command bound to
  `j` with `count=5` added.
* A key that is both a complete binding and a valid prefix resolves
  after a configurable timeout with no further key; default 50 ms,
  overridable per session for remote use (100 ms or more). The shipped
  profiles in milestone 2 avoid this case for `g` by never binding `g`
  alone, only sequences starting with it, so the common path never
  waits.
* The pending (incomplete) sequence and the count typed so far are
  exposed as read-only state, so a client can display `"2g"` while
  typing without anything being dispatched yet.
* An unmatched sequence (no binding, no continuing prefix) silently
  resets to empty; it is not an error, matching readline and vi.
* `esc` at any point in a pending sequence cancels it and clears the
  count, independent of whatever `esc` itself is bound to.
* Out of scope: reading raw terminal bytes. This story consumes
  already-parsed `Key` values; nothing here touches a tty.

## Acceptance criteria

- [ ] Feeding `g g` in a context where only `g g` (not bare `g`) is
      bound resolves to that command immediately, no timeout wait.
- [ ] Feeding `5 j`, where `j` is bound to `view.scroll unit=line`,
      resolves to that command with `count=5`.
- [ ] A key bound both directly and as a prefix resolves as the direct
      binding only after the configured timeout elapses with no
      continuation.
- [ ] The pending-sequence state reads `"2g"` after `2` then `g` are
      fed against an open `g …` prefix, before resolution.
- [ ] `esc` clears an in-progress count and sequence, returning to the
      empty pending state.
- [ ] An unbound sequence (no match, no prefix) clears the pending
      state without resolving to any command.
- [ ] Property test: for any sequence of keys fed in, the trie never
      panics and always ends in either a resolved command or an empty
      pending state.

## Execution notes

* **Crates:** codeless-keymap.
* **Commands:** none (exposed by the `feed` story).
* **Depends on:** notation.
* **Model:** sonnet.
