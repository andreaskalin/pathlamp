# zellij and tmux smoke tests

As a maintainer
I want CI to run codeless inside real zellij and tmux sessions and
check the captured screen
so that a change that looks correct in the PTY harness but breaks
under an actual multiplexer is caught before it reaches Andreas's
real chain.

## Refinement

* Two CI jobs, one driving zellij and one driving tmux, each: starts
  the multiplexer with a fixed layout, runs `codeless` inside a pane,
  sends a small scripted sequence of keys, and captures the pane
  content for comparison. tmux uses `send-keys` and
  `capture-pane -p -e`, as recorded in research section 9's testing
  table; zellij's equivalent action/capture mechanism is used the same
  way.
* This is deliberately a *smoke* test, not a full re-run of every
  story's harness suite: it exists to catch multiplexer-specific
  breakage (re-encoded keys, stripped sequences, reflow on attach)
  that `codeless-ptytest` alone cannot see, since the harness talks to
  the real binary directly, with no multiplexer in between.
* Coverage in this story: start and quit, a resize (multiplexer pane
  resized, not the harness's own PTY resize), and one `clip.copy`
  through the multiplexer (proving OSC 52 survives zellij's
  decode-and-re-emit and tmux's `set-clipboard on` requirement from
  milestone 3). Mouse-through-multiplexer is documented as a known
  gap if it cannot be captured non-interactively in CI; note this
  explicitly rather than silently skipping it.
* The exact installed zellij/tmux versions used in CI are pinned and
  recorded (mirroring the research's own note that the remote host's
  zellij version is unknown, `[U]`, and that behaviour is
  version-sensitive — for example the fragmented-STDIN fixes in
  zellij 0.44.0/0.45.0). A version bump in CI is a deliberate, visible
  change, not silent drift.
* Out of scope: an interactive human check of the real chain (kitty →
  et → zellij → bash) — that stays a manual `⚠️` checklist run by
  Andreas; this story only automates what a CI runner (no real
  terminal, no et) can exercise.

## Acceptance criteria

- [ ] The zellij CI job starts codeless in a pane, sends a scripted
      key sequence, and the captured pane content matches an expected
      snapshot.
- [ ] The tmux CI job does the same, with `set-clipboard on` set for
      the clipboard portion of the script.
- [ ] The zellij job resizes the pane mid-session and the captured
      screen after resize matches the expected reflowed snapshot.
- [ ] The tmux job's `clip.copy` step results in the OSC 52 sequence
      reaching tmux's clipboard buffer (verified via `get-clipboard`
      or the equivalent capture available in the pinned tmux version).
- [ ] Both jobs fail loudly (non-zero exit, readable diff) on a
      captured-screen mismatch, and pass on an unmodified `main`.

## Execution notes

* **Crates:** codeless-ptytest (shared harness helpers where
  reusable), xtask (CI job wiring).
* **Commands:** none.
* **Depends on:** term/milestone-1, term/milestone-3, term/milestone-4.
* **Model:** opus.
