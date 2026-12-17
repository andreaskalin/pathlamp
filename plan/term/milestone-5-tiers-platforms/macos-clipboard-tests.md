# The clipboard tests know macOS has pbcopy

As a developer
I want the native-clipboard tests to test what macOS runs
so that the `macos` job proves `clip.copy` under `native` there.

## Refinement

* Found in GitHub run 49739070710 (2026-12-16), job `macos`; sorted in [notes](notes.md), "GitHub run 49739070710".
* `crates/pathlamp/tests/clip_native.rs` (11 tests), `clip_both.rs`
  (4) and `tier_c.rs`'s `clip_copy_both_ways_on_a_vt100…` put fake
  `xclip`, `xsel` and `wl-copy` on `PATH`; on macOS the backend
  looks for `pbcopy` only (`candidates(Os::MacOs)`), so every copy is
  `clip.native_missing`.
* **Fix:** the tests that are about choosing among Linux programs
  (xclip, xsel, wl-copy, Wayland, XWayland) are Linux-only; the tests
  that are about native copying as such (text on standard input, the
  cap, spawn failure, the 1004 messages, both legs, `run`) put a fake
  of the program the platform looks for (`pbcopy` on macOS), found by
  asking the platform crate, not by a `cfg` in the test where avoidable.
  This is [macos](macos.md)'s pbcopy criterion.

## Acceptance criteria

- [x] On macOS `clip_native`, `clip_both` and `tier_c`'s clipboard test
      pass in the `macos` job, with `pbcopy` the chosen backend (one
      assertion), and still pass on Linux.

## Execution notes

* **Crates:** pathlamp (tests), maybe pathlamp-platform (asking the
  candidates). No behaviour: one agent. **Points:** 2. **Model:** sonnet.

## Verified (2026-12-17)

* GitHub run 49880498835 on `main` (f244f9fa): the story's tests pass in the macos job. Ticked.
