# Terminal track

Everything pathlamp knows about terminals lives here: what the
terminal can do, how to enter and leave it safely, suspend and
resume, resize, the clipboard, hyperlinks, the mouse, and the
fallbacks for older terminals and other platforms. This track turns
`docs/research/terminal-compatibility.md` into work: its verified
facts, its pitfalls and its `[V]`/`[I]`/`[U]` markings carry through
into the stories below.

The track owns the `pathlamp-term` crate, the `signals`, `tty` and
`clipboard` modules of `pathlamp-platform`, and the development-only
`pathlamp-ptytest` crate. It owns
the `term` and `clip` command namespaces, and one story
(`resize-and-redraw`) exposes the existing `view.redraw` command,
whose behaviour under resize is a terminal-lifecycle concern even
though the namespace belongs to the view layer.

This is its own track, and not folded into `pathlamp-tui`, because
only `pathlamp-term` is allowed to write escape sequences, and only
`pathlamp-platform` to contain platform conditions (`CLAUDE.md`, hard
rules). Keeping that one place
small and well tested is what lets every other track stay portable.
The owner's everyday stack is kitty → Eternal Terminal → zellij →
bash: a long chain with one full terminal emulator in the middle
(zellij) that parses and re-renders everything and is the only layer
that strips or rewrites the byte stream. Most of the track's care goes
into behaving well through that chain, not into any single terminal.

Execution order: milestone 1 is phase 1, alongside `core/milestone-1`
— the first demonstrable product already draws styled text, so
lifecycle safety and style degradation have to exist from the start.
Milestones 2, 3 and 4 are phase 3, once the rest of the session and
view layer exist to drive them. Milestone 5 is phase 4, the portability
pass, and its CI needs decision D3 before it can run on hosted
macOS/Windows runners.

Design stances:

* **One place for terminal knowledge.** Only `pathlamp-term` writes
  escape sequences, and only `pathlamp-platform` contains
  `cfg(unix)` or `cfg(windows)` (`CLAUDE.md` hard rule;
  `terminal-compatibility.md` design rule 12). Every other crate is
  agnostic to terminal and platform.
* **Progressive enhancement.** One `Caps` struct is filled from
  overrides, then the environment, then queries; every field can be
  overridden by the user. The first frame renders from the
  environment and upgrades when replies arrive (research design rule
  1, section 0's query strategy).
* **Never trust the environment to be fresh.** Eternal Terminal and
  ssh do not forward `COLORTERM` (research section 0, `SshSetupHandler.cpp`
  / `TerminalClient.cpp`, `[V]`), and a zellij session keeps the
  environment from when it was created, so `TERM`/`COLORTERM` go stale
  across reattach from a different terminal (`[I]`). `xterm-kitty`
  without `COLORTERM` must still mean true colour.
* **crossterm, behind our own layer.** It needs no terminfo on the
  remote, which matters because `TERM=xterm-kitty` is forwarded to
  hosts that often lack that entry, and it is the only mature backend
  covering Windows (research section 1). Its own colour detection is
  not used: `available_color_count()` only checks `COLORTERM` and
  whether `TERM` contains "256", so `xterm-kitty` alone yields 8
  colours (research section 5, `[V]` from `style.rs`).
* **One restore routine.** Quit, panic, SIGTERM, SIGHUP and suspend
  all run the same code. A terminal left in raw mode is the worst bug
  a terminal program can have (research section 2's suspend/resume
  sequence and pitfalls).
* **A test harness of our own.** About 200 lines on `portable-pty` and
  `vt100`, running the real binary in a pseudo-terminal, because the
  existing alternatives are young, low-download or mid-rewrite
  (research section 9).
* **Mouse is optional and releasable.** The reader must always be able
  to give the mouse back to the terminal or the multiplexer, because
  shift-drag bypass is crude through zellij (whole-screen selection,
  including frames) and Ctrl+wheel is taken for pane resize (research
  section 0 and section 3).
* **No kitty keyboard protocol in the first release.** A viewer does
  not need it, zellij only passes its first progressive-enhancement
  layer to pane apps, and any flags pushed must be popped on every
  exit path (research section 6's verdict).
* **No images in the first release.** They are deferred behind an
  `ImageRenderer` trait; the default `chafa-dyn` feature of
  ratatui-image links libchafa and would break static musl builds
  (research section 7).

## Milestones

* [x] **Milestone 1 — Harness and lifecycle** ([milestone-1-harness-lifecycle.md](milestone-1-harness-lifecycle.md)) — 30 pts
  The test harness that proves terminal behaviour, environment-based
  capabilities, style degradation, and a single lifecycle that enters
  and leaves the terminal correctly on quit, panic, signal and
  suspend.
  Demo: suspend and resume in kitty with a correct screen; `kill
  -TERM` leaves the shell usable.
* [x] **Milestone 2 — Capabilities** ([milestone-2-capabilities.md](milestone-2-capabilities.md)) — 16 pts
  Terminal queries that upgrade the capabilities detected from the
  environment, including through a multiplexer and over a slow link,
  plus glyph sets and background detection.
  Demo: `pathlamp caps` shows what was detected and from where, and a
  forced `TERM=vt100` render degrades correctly.
* [x] **Milestone 3 — Clipboard and hyperlinks** ([milestone-3-clipboard-hyperlinks.md](milestone-3-clipboard-hyperlinks.md)) — 21 pts
  Copying text from a remote host to the local clipboard over OSC 52,
  a clipboard policy that chooses OSC 52 or the native clipboard, and
  terminal hyperlinks.
  Demo: `clip.copy` on the remote host inside zellij pastes locally in
  kitty.
* [x] **Milestone 4 — Mouse** ([milestone-4-mouse.md](milestone-4-mouse.md)) — 8 pts
  Mouse input that works through zellij without flooding slow links,
  and a runtime toggle that gives the mouse back.
  Demo: click and scroll inside pathlamp in a zellij pane, then toggle
  the mouse off and select text with zellij's own selection.
* [x] **Milestone 5 — Tiers and platforms** ([milestone-5-tiers-platforms.md](milestone-5-tiers-platforms.md)) — 100 pts
  Plain output when there is no terminal, old-terminal support down to
  vt100, multiplexer smoke tests, and macOS and best-effort Windows.
  Demo: `TERM=vt100 pathlamp README.md` renders mono, ASCII, keyboard
  only.
* [ ] **Milestone 6 — Platforms after 0.2.0** ([milestone-6-after-0-2.md](milestone-6-after-0-2.md)) — 10 pts
  What the reviews of the Windows viewer and the first use on macOS
  found, and 0.2.0 did not wait for.
  Demo: a viewer that fails to start leaves the shell as it was.
* [ ] **Milestone 7 — More terminals** ([milestone-7-more-terminals.md](milestone-7-more-terminals.md)) — 15 pts
  PuTTY, links in Windows Terminal, terminals that change their
  colours while pathlamp runs, and small faults on Windows and in
  Apple's Terminal (0.7, P136, P138).
  Demo: over ssh from PuTTY, `y` says that the copy cannot be taken and
  what to do instead.

Total: 200 pts across 7 milestones.
