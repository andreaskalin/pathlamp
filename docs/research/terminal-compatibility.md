# Research: terminal compatibility, legacy terminals, portability

*Investigated 2026-09-27 by a research subagent. Nothing was tested
empirically; all behavioural claims come from reading sources.*

Legend: **[V]** verified from a primary source (crates.io API, upstream
source, changelog, official docs). **[I]** inference from source or
architecture, not tested. **[U]** could not verify.

Installed on Andreas's machine [V]: kitty 0.32.2 (Ubuntu 24.04 package;
upstream is 0.49.1), zellij 0.44.3 (upstream 0.45.1), et 7.0.0, mosh
1.4.0, rustc 1.94.0. The remote host's zellij version is unknown.

## Design rules (the conclusion)

1. One `Caps` struct, filled from overrides, then env, then queries.
   Every field is user-overridable. Render first and upgrade later.
   Query deadline 1 s, DA1 as the fence, late replies swallowed.
2. Never trust `COLORTERM` to be present or `TERM` to be fresh.
   Persistent sessions and et/ssh make both unreliable.
3. Degrade styles once at the theme-to-capability boundary. No widget
   emits raw colours.
4. The keymap must be complete with unmodified keys. Ctrl and Alt chords
   are aliases. Never depend on the ambiguous chords in the table in
   section 0.
5. Kitty keyboard protocol off by default in v1. If enabled, flag 1 only
   and popped on every exit path.
6. One restore routine shared by quit, panic, SIGTERM/SIGHUP and
   suspend. Resume is idempotent with a full redraw. Manual redraw key.
7. Mouse is optional and toggleable at runtime. Request modes
   1000/1002/1006 only. Never bind Ctrl+wheel. Provide keyboard
   selection with OSC 52.
8. OSC 52 always with an explicit `c` selection, size-capped, with
   visible feedback. One clipboard path at a time.
9. Sanitise all file content before it reaches the terminal.
10. Tier D: when stdout is not a tty or `TERM=dumb`, behave like `cat`.
11. Read keys from the tty, not stdin, so piped input works. Test this
    on macOS.
12. Platform code only under `platform/`. No C dependencies, so static
    musl builds stay trivial.
13. Images behind a trait, deferred past v1.
14. End-to-end tests run the real binary in a PTY at fixed size and env.
    They include byte-at-a-time input, resize and suspend/resume cases,
    plus a zellij and tmux smoke job.

---

## 0. Primary acceptance target: kitty → et → zellij → bash

### What each layer does

| Layer | Role | Effect on the byte stream |
|---|---|---|
| kitty | Real terminal | Supports everything listed below. |
| et 7.0.0 | Transport, TCP port 2022, ssh only for the handshake | Raw pty byte stream, no terminal emulation [V: eternalterminal.dev/howitworks, docs/protocol.md]. Forwards `TERM` (defaults to `xterm-256color` if unset) plus explicitly configured env vars. No `COLORTERM` forwarding found in `SshSetupHandler.cpp` / `TerminalClient.cpp` [V for the files read]. |
| zellij | Full terminal emulator on the remote | Parses everything and re-renders. This is the only layer that strips or rewrites. |
| bash | Shell | Inherits env from when the zellij session was created. Zellij sets `ZELLIJ*` vars but no code was found setting `TERM`/`COLORTERM` for panes, so they go stale across reattach from a different terminal [I]. |

### Feature survival

| Feature | End to end | Notes |
|---|---|---|
| Truecolor | Yes | `COLORTERM` is probably unset on the remote, so detect from `TERM=xterm-kitty` or a user override. |
| Italic, strikethrough | Yes [I] | |
| Undercurl, underline colour | Yes, with caveats | `styled_underlines` defaults to true [V default.kdl]. Known colour glitches (zellij #3336). |
| SGR mouse: click, drag, wheel | Yes | Zellij forwards to panes that request mouse, with pane-relative coordinates [V changelog]. Ctrl+wheel is taken by zellij for pane resize, so do not bind it. |
| Shift-drag native selection | Works, but crude | Both kitty and zellij use Shift as the bypass [V both docs]. Shift-drag therefore gives kitty's selection across the whole zellij screen, including frames and neighbouring panes [I]. |
| OSC 52 write | Yes | Zellij decodes it (payload must be valid UTF-8), then re-emits OSC 52 to the host [V grid.rs]. The selection parameter is not preserved [I]. |
| OSC 52 read | No by default | Disabled since 0.45.0 (`dangerously_enable_paste_buffer_read`) [V]. |
| OSC 8 hyperlinks | Yes | `osc8_hyperlinks` defaults to true per default.kdl on main [V]. The docs page summary said false, so check on the installed version. `file://` links to remote paths will not open locally [I]. |
| Kitty keyboard protocol | Flag 1 only | See below. |
| Images | Only with zellij ≥ 0.45.0 | Kitty graphics landed in 0.45.0 (PR #5428) [V]. Zellij 0.44.x has sixel only, and kitty does not implement sixel, so no images on 0.44.3 [I]. |
| Synchronized output (2026) | Yes | Zellij answers DECRQM 2026 [V]. |

**`copy_command` warning**: if set in the remote zellij config, it runs
on the remote host and is useless over et. Leave it unset so zellij uses
OSC 52.

**Mouse design consequence**: codeless needs a "release mouse" toggle so
zellij's pane-aware selection (with `copy_on_select`) can be used, plus
its own keyboard selection and OSC 52 yank.

### Kitty keyboard protocol through zellij [V from source]

- Zellij writes `CSI > 1 u` to the host at startup unless
  `support_kitty_keyboard_protocol false` (`zellij-client/src/lib.rs`).
- For pane apps it supports only flag 1 (disambiguate). The source
  comment reads "Zellij only supports the first progressive enhancement
  layer".
- It answers `CSI ? u` with `?1u` or `?0u`.
- Pane apps that did not opt in get keys re-encoded to legacy bytes.
  Keys that cannot be expressed are dropped silently ("we'll return a
  None here and write nothing").

### Zellij default-preset key conflicts [V default.kdl]

| Intercepted in normal mode | Action |
|---|---|
| Ctrl-g | Lock |
| Ctrl-p / Ctrl-t / Ctrl-n / Ctrl-h / Ctrl-s / Ctrl-o / Ctrl-b | Pane / tab / resize / move / scroll / session / tmux modes |
| Ctrl-q | Quit zellij |
| Alt-f, Alt-n, Alt-i, Alt-o, Alt-p, Alt-Shift-p | Floating panes, new pane, move tab, pane groups |
| Alt-h/j/k/l and Alt-arrows | Focus movement |
| Alt-= / Alt-+ / Alt-- | Resize |
| Alt-[ / Alt-] | Swap layouts |

Ctrl-f, Ctrl-b, Ctrl-d and Ctrl-u, the classic pager keys, collide only
partly: Ctrl-b is taken. The "unlock-first" preset removes the
collisions by requiring Ctrl-g first [V zellij 0.41 news]; its exact
residual bindings are [U].

Design consequence: every Ctrl/Alt binding needs an unmodified
alternative (`space`/`b`, `d`/`u`, `j`/`k`, `g`/`G`, `/`, `n`/`N`).

### Ctrl-Z inside a zellij pane

- Zellij does not bind Ctrl-z. It arrives as `CSI 122;5u` and is
  translated to 0x1A for the pane [I from the encode path].
- Job control under bash works normally [I].
- If codeless is the pane's direct command (`zellij run -- codeless`, a
  layout command pane), there is no shell to return to and suspending
  would freeze the pane. Detect this (session leader, or parent is not a
  job-control shell) and refuse with a message [I].

### Reconnect behaviour

- **et**: both sides buffer and replay by sequence number
  (BackedReader/BackedWriter) [V]. The app sees nothing, except a resize
  if the client window changed and a burst of queued keystrokes [I].
  Buffer overflow behaviour is [U].
- **zellij reattach**: zellij repaints from its own grid. The app gets
  SIGWINCH only if the pane size changed [I]. Focus events on remote
  attach were fixed in 0.45.1 (#5527) [V].
- **App obligations**: treat every resize as a full redraw, make redraw
  idempotent, provide a manual redraw key (`Ctrl-L` and `r`), and never
  block on state assumed from startup.

### Terminal queries through the chain

| Query | Who answers | Latency |
|---|---|---|
| DA1 | Zellij: `CSI ?62;52c`, or `?62;4;52c` when the host has sixel | Local to the remote host |
| DA2, XTVERSION (`Zellij(<ver>)`), kitty `CSI ? u`, DECRQM 2026/2031 | Zellij | Local |
| XTGETTCAP | Zellij on main answers only `Ms`; everything else gets a negative reply [V grid.rs]. Issue #4320 is still open and the release containing this is [U]. | Local |
| OSC 10/11/4 colour queries, OSC 52 read | Forwarded to the host [V] | Full network round trip. Zellij #5606 reports 20-40 ms per query and stalls. |

A negative XTGETTCAP reply for `RGB`/`Tc` must not be read as "no
truecolor".

Recommended query strategy:

1. Render immediately from env-derived capabilities.
2. Send one batch ending with DA1 as the fence.
3. Upgrade capabilities when replies arrive.
4. Hard deadline of 1000 ms, configurable, with a `--no-query` option.
5. Keep parsing and swallowing late replies so they never become
   keystrokes, and drain input before exit.

### The undo key case (Ctrl-/ , Ctrl-_ , C-x u, C-x C-u)

**Verified:**

- Kitty legacy mode sends 0x1F for both Ctrl-/ and Ctrl-_. With flag 1
  active, Ctrl-/ becomes `CSI 47;5u` (kitty keyboard protocol docs).
- Zellij turns flag 1 on at the host, so inside zellij kitty no longer
  sends 0x1F.
- For bash, zellij re-encodes through its vendored termwiz
  `KeyCode::encode` in xterm mode (`data.rs::serialize_non_kitty`,
  `terminal_pane.rs`). The `ctrl_mapping` table has
  `'_' | '7' | '/' => 0x1F`.
- Fragmented CSI-u input over remote links is a documented zellij bug
  class:
  - #4157 (open): "99;133u" garbage over ssh, intermittent, triggers
    undo in helix.
  - #4453 (closed 2026-06-30): held Ctrl-E over ssh produced undo in
    neovim.
  - Fixes: 0.44.0 #4623 "better handle STDIN segmentation with latency",
    0.45.0 #5320 "fragmented STDIN causing garbage input on slow SSH
    connections", 0.45.0 #5323.
  - The locally installed 0.44.3 predates #5320.

**Inferred from reading the code, not run:**

- Ctrl-/ on a US layout becomes `Char('/')+Ctrl`, which maps to 0x1F. It
  should work.
- Ctrl-_ is physically Ctrl+Shift+minus. Kitty reports the unshifted
  key, `CSI 45;6u`. Zellij parses `Char('-')+Ctrl+Shift`; termwiz strips
  Shift for punctuation; `ctrl_mapping('-')` is None; the fallthrough
  emits a literal `-`. So Ctrl-_ most likely inserts "-" instead of
  undoing.
- On layouts where `/` is Shift+7 (German, Nordic), Ctrl-/ becomes
  `Char('7')+Ctrl+Shift`, which maps to 0x1F and works by coincidence.
- C-x u and C-x C-u translate correctly unless hit by the fragmentation
  bug.

No zellij issue specifically naming Ctrl-_ or Ctrl-/ was found [U].
Related: #4509 (C-\ binding, open), #3723, #3852, #5017.

**Most likely explanation of "recurrently fails"**: the deterministic
Ctrl-_ mistranslation, the intermittent fragmentation over et, or both.

**To confirm**: run `kitten show-key -m kitty` outside zellij and
`cat -v` inside zellij.

**Workarounds, in order of preference:**

1. Upgrade the remote zellij to ≥ 0.45.1.
2. Use Ctrl-/ or C-x C-u instead of Ctrl-_.
3. Set `support_kitty_keyboard_protocol false` in zellij. Kitty then
   sends 0x1F again; the cost is losing multi-modifier zellij bindings.

### Keys to avoid or double-bind

| Chord | Problem | Rule |
|---|---|---|
| Ctrl-/ , Ctrl-_ , Ctrl-7 | All 0x1F in legacy mode; layout dependent; mistranslated by multiplexers | Never the sole binding |
| Ctrl-i vs Tab, Ctrl-m vs Enter, Ctrl-[ vs Esc | Identical bytes in legacy mode | Treat as the same key; never bind them differently |
| Ctrl-h vs Backspace | 0x08 vs 0x7F varies; zellij #3852; Ctrl-h is also zellij move mode | Bind both to the same action |
| Ctrl-space / Ctrl-@ / Ctrl-2 | NUL; often swallowed | Avoid |
| Alt-x (ESC prefix vs 8-bit) | Ambiguous with Esc followed by a key; needs a timeout; zellij takes many Alt chords | Optional aliases only. Esc timeout around 50 ms locally, 100 ms or more remotely, configurable |
| Ctrl-Shift-letter, Shift-Enter, Ctrl-Enter, Ctrl-Tab | Not expressible in legacy mode; dropped by zellij for non-kitty panes | Do not use in defaults |
| Ctrl-s / Ctrl-q | XON/XOFF; zellij scroll and quit | Avoid |
| Ctrl-p / n / t / o / g / b | Zellij modes; Ctrl-b is the tmux prefix | Always provide a plain-key alternative |
| Ctrl-z, Ctrl-c, Ctrl-\ | Job control and signals | Reserve for suspend and quit only |
| F-keys, Home/End, modified arrows | Encodings vary (`CSI 1;5C` vs others) | Aliases only |

Safe core: unmodified printable keys, arrows, PgUp/PgDn, Enter, Esc,
Tab, Space, Backspace.

---

## 1. Rust TUI stack

| Crate | Version (date) | License | MSRV | Notes |
|---|---|---|---|---|
| ratatui | 0.30.2 (2026-06-19) | MIT | 1.88.0 | 0.29.0 was 2024-10-21; 0.30.0 was 2025-12-26 (MSRV 1.86); 0.30.1 was 2026-06-05 |
| ratatui-core / -widgets / -crossterm | 0.1.2 / 0.3.2 / 0.1.2 | MIT | 1.88.0 | Split introduced in 0.30.0 |
| crossterm | 0.29.0 (2025-04-05) | MIT | 1.63 | No release in 17 months; master is active (last commit 2026-09-14), edition 2024, MSRV 1.85 |
| termion | 4.0.6 (2025-11-21) | MIT | n/a | Unix only |
| termwiz | 0.23.3 (2025-03-20) | MIT | n/a | terminfo-aware; ratatui-image README says it does not work with that crate |
| termina | 0.4.0 (2026-08-31) | MIT OR MPL-2.0 | 1.71 | Helix's new library; exposes raw escape events; ratatui backend added in 0.30.2; young |
| tuirealm | 4.1.0 (2026-05-02) | MIT | 1.88 | Component framework on top of ratatui |
| cursive | 0.21.1 (2024-08-03) | MIT | n/a | Stale; dialog-oriented |

All [V] from the crates.io API.

**Cadence**: about one breaking 0.x release per year, with patch
releases in between. 0.31 is in development: the `Backend` trait gains
`save_cursor_position`/`restore_cursor_position`.

**0.30.0 breaking changes** [V BREAKING-CHANGES.md]:

- Workspace split into separate crates.
- `block::Title` removed.
- `Alignment` renamed to `HorizontalAlignment`.
- `Backend` needs an associated `Error` type and `clear_region`.
- Backend conversions replaced by `FromCrossterm`/`IntoCrossterm`
  traits.
- `Flex::SpaceAround` semantics changed.
- `layout-cache` is now feature-gated.
- `Marker` is non-exhaustive.
- Feature flags `crossterm_0_28` / `crossterm_0_29` select the crossterm
  version.

**Recommendation: ratatui 0.30.x with crossterm 0.29**, depending on
`ratatui` in the app. Put all terminal I/O behind one in-house `term`
module that owns capabilities, enter/leave, and raw escape output for
OSC 52, OSC 8 and queries.

Why crossterm:

- It is the ratatui default and best tested.
- It is the only mature backend covering Windows.
- It does not need terminfo on the remote, which matters because
  `TERM=xterm-kitty` is forwarded by et and ssh to hosts that often lack
  that entry.
- It has kitty keyboard, bracketed paste, focus events, an `osc52`
  feature and `use-dev-tty`.

Keep termina on the watch list: Helix master has already moved to it.

---

## 2. Ctrl-Z suspend (SIGTSTP / SIGCONT)

Raw mode clears ISIG, so Ctrl-Z arrives as a key (0x1A, or `CSI 122;5u`
in kitty mode), not as a signal.

**Suspend sequence:**

1. Pop kitty keyboard flags.
2. Disable mouse, bracketed paste and focus reporting.
3. Show the cursor and reset SGR.
4. Leave the alternate screen.
5. Disable raw mode.
6. Flush.
7. Stop the process.

**On SIGCONT:**

1. Enable raw mode and re-enter the alternate screen.
2. Re-enable modes.
3. Re-query the size.
4. `terminal.clear()` and a full redraw.

**Reference implementations:**

- Ratatui recipe [V]: `signal_hook::low_level::raise(SIGTSTP)` under
  `#[cfg(not(windows))]`.
- Helix master [V application.rs]: signal-hook 0.4 with
  signal-hook-tokio, listening for SIGTSTP, SIGCONT, SIGUSR1, SIGTERM
  and SIGINT.
  - On SIGTSTP it calls `restore_term()` then `libc::kill(0, SIGSTOP)`.
    It sends SIGSTOP to the whole process group so a parent such as
    `git commit` does not leave the tty stuck (references signal-hook
    #132).
  - On SIGCONT it retries `terminal.claim()` up to 10 times (references
    neovim #12322), then resizes, clears and renders.
  - On Windows the handler is a no-op.

**Pitfalls:**

- With a SIGTSTP handler installed, `raise(SIGTSTP)` re-enters the
  handler. Use `signal_hook::low_level::emulate_default_handler` or
  SIGSTOP.
- SIGCONT can arrive without your own suspend, for example after an
  external SIGSTOP. Make resume idempotent.
- The shell restores its own termios on `fg`, so raw mode must be
  re-enabled.
- crossterm 0.29 depends on signal-hook 0.3.17 [V Cargo.toml]. Using
  signal-hook 0.4.4 as well compiles both.
- Do not suspend when there is no job-control parent.
- Panic hook and SIGTERM/SIGHUP paths must run the same restore code.

Crates: signal-hook 0.4.4 (MIT/Apache), rustix 1.1.5, nix 0.31.3 (MIT),
libc.

---

## 3. Mouse

- crossterm `EnableMouseCapture` emits
  `?1000h ?1002h ?1003h ?1015h ?1006h` [V via the mosh-termux analysis].
- Mode 1003 (any-motion) floods slow links. A viewer needs only 1000,
  1002 and 1006. Consider emitting those directly [I].
- mosh through 1.4.0 collapses the modes to 1003+1006. That works on
  normal terminals and breaks on Termux (upstream PR #1405) [V].
- Native-selection bypass is Shift in kitty, zellij and
  tmux/xterm-style terminals [V for kitty and zellij; tmux is [U] and
  terminal dependent].

**Strategy used by other TUIs, and recommended here** — offer all of:

1. Keyboard visual/copy mode with OSC 52 yank.
2. App-level mouse drag selection with OSC 52, which excludes line
   numbers and gutters.
3. A runtime toggle that releases mouse capture.
4. `--mouse=never` and a config option.
5. Documentation of Shift-drag.

---

## 4. Clipboard over ssh (OSC 52)

| Environment | Write | Notes |
|---|---|---|
| kitty | Yes | Default `clipboard_control` permits write; read asks the user [U for 0.49 exact defaults] |
| ssh, et | Transparent | |
| tmux | Off by default for pane apps | `set-clipboard` defaults to `external`, which discards OSC 52 from pane apps; needs `set -s set-clipboard on` [V]. 3.5 passes the selection parameter, 3.6 works in popups, 3.8-rc adds `get-clipboard` [V CHANGES]. About 32 KB limit [U, secondary source]. |
| zellij | Yes | Re-emitted; advertised in DA1; read is off by default since 0.45.0 [V] |
| mosh 1.4.0 | Partial | Accepts only `52;c;…`. An empty selection parameter is dropped. PR #1104 has been open since 2020. Identical text copied twice is not re-sent (#1090). No read. [V] |

**mosh status in 2026**: 1.4.0 (2022-10-27) is still the latest release.
Master's last commits are from 2026-03-22 and add OSC 8. [V]

**Size**: the xterm convention is 100 000 bytes per sequence, about
74 994 bytes of text. Some terminals allow far less [secondary sources].
Cap at roughly 74 KB and tell the user when truncating or refusing.

**Always emit** `ESC ] 52 ; c ; <base64> ESC \` with an explicit `c`.

**Fallbacks**:

- arboard 3.6.1 (MIT OR Apache-2.0, 1Password) [V].
- External `wl-copy`, `xclip`, `xsel`, `pbcopy`, `clip.exe`.

**Policy**: remote session (`SSH_CONNECTION`/`SSH_TTY` set, or no
`DISPLAY`/`WAYLAND_DISPLAY`) uses OSC 52; local uses native. Choose one,
not both, because double writes race. User override:
`clipboard = auto|osc52|native|command:<cmd>|off`.

*Planner's note:* et does not set `SSH_CONNECTION` for the session in
the same way ssh does; remote detection must not rely on it alone. Treat
as [U] and verify in the clipboard story.

---

## 5. Colour and attributes

| Environment | Truecolor | Other attributes |
|---|---|---|
| mosh 1.4.0 | Yes [V release notes] | Italic yes. Faint and strikethrough not supported (PR #1380, opened 2026-03-28). Undercurl and coloured underline dropped. OSC 8 only on master. |
| tmux | Needs `terminal-features ',xterm-kitty:RGB'` or a `Tc` override for the outer TERM | 3.6 sets `COLORTERM` as a hint. Undercurl needs `Smulx`. OSC 8 since 3.2; shown in copy mode since 3.4. [V CHANGES] |
| zellij | Yes | See section 0 |
| et, ssh | Transparent | `COLORTERM` is not forwarded |

**Detection order:**

1. User override.
2. `NO_COLOR`.
3. `COLORTERM=truecolor|24bit`.
4. `TERM` allow-list: `xterm-kitty`, `*-direct`, `alacritty`, `wezterm`,
   `foot*`, `xterm-ghostty`.
5. Query results.
6. `TERM` containing `256color` gives 256.
7. `linux`, `vt*`, `ansi` give 16/8 or mono.
8. `dumb` gives none.

Do not rely on crossterm's `available_color_count()`. It checks only
`COLORTERM`, then whether `TERM` contains "256", otherwise returns 8.
`xterm-kitty` without `COLORTERM` therefore yields 8 [V style.rs].

**Degradation** happens once, when resolving the theme to the terminal's
capabilities:

- RGB → nearest of xterm-256 → nearest of 16 → mono.
- Undercurl → plain underline.
- Italic → none (or underline for emphasis).
- Strikethrough → `~text~`.

---

## 6. Kitty keyboard protocol

- crossterm: `PushKeyboardEnhancementFlags`,
  `PopKeyboardEnhancementFlags`, `supports_keyboard_enhancement()` [V].
- zellij: flag 1 only.
- tmux 3.7c: no native kitty protocol. PR #5615 is open with review
  issues. `extended-keys` with `csi-u` format exists [V].
- mosh: unsupported, legacy keys only [secondary].
- Windows Terminal Preview 1.25 added the protocol [secondary].

**Verdict**: a viewer does not need it. Ship v1 with it off
(`keyboard-protocol = off|auto`). If enabled later, request flag 1 only.
It must be popped on every exit path, including panic and suspend. The
keymap must be fully usable in legacy mode.

---

## 7. Images

- ratatui-image 11.1.0 (2026-09-17; 12.0.0-rc.0 exists), MIT, MSRV 1.86,
  releasing actively [V].
- Protocols: kitty (with unicode placeholders), sixel, iTerm2,
  half-block fallback.
- Default feature `chafa-dyn` links libchafa, which conflicts with
  static musl builds. Disable default features. [V README]
- tmux: needs `allow-passthrough on` (default off) and is reported as
  inconsistent. Sixel needs a build with `--enable-sixel`.
- zellij: kitty graphics from 0.45.0.
- mosh: none.
- ssh, et: direct base64 transfer only, limited by bandwidth.

**Tried since, 2026-12-26**: see `diagrams-maths-images.md`. zellij refuses
the Unicode placeholders ratatui-image draws with, so that note recommends
writing the kitty protocol ourselves. What follows is the older advice.

**Recommendation**: defer to after v1. In v1 render `[image: alt] path`
with an OSC 8 link, behind an `ImageRenderer` trait so ratatui-image can
be added later.

---

## 8. Unicode, tabs, editorconfig

- unicode-width 0.2.2 (MIT OR Apache-2.0, MSRV 1.66).
- unicode-segmentation 1.13.3 (MIT OR Apache-2.0, MSRV 1.85).

**Pitfalls:**

- The terminal and each multiplexer compute widths with their own
  tables. Emoji ZWJ sequences, VS16, flags and East Asian ambiguous
  width cause drift. Iterate by grapheme, measure by width, and offer
  `--ambiguous-width=1|2`. [I]
- ratatui does not expand tabs. Expand them yourself by display column,
  not byte offset.
- **Sanitise file content.** Raw ESC, C0/C1 controls and bidi overrides
  in a viewed file would otherwise be executed by the terminal. Render
  them as `^[` or `U+FFFD`. This is a security requirement for a viewer.
- Handle invalid UTF-8 lossily, plus CRLF and very long lines.

**editorconfig**:

- `ec4rs` 1.2.0 (2025-04-19), Apache-2.0, MSRV 1.56. 2.0.0-rc.1 updated
  2026-07-21, MSRV 1.79. Maintained. [V]
- `editorconfig` 1.0.0 (2017), MIT, unmaintained. [V]
- Use ec4rs for `indent_size`, `tab_width` and `charset`.

---

## 9. Testing

| Layer | Tooling |
|---|---|
| 1. Pure logic (keymap, layout, wrapping, capability degradation) | Plain unit tests |
| 2. Rendering | ratatui `TestBackend` with insta 1.48.0 (Apache-2.0) snapshots [V ratatui recipe]. It does not cover the event loop, setup/teardown, or styles in the plain text dump. |
| 3. End to end, real binary in a PTY | portable-pty 0.9.0 (MIT) with vt100 0.16.2 (MIT) screen model, then insta |

Alternatives and adjuncts [V versions]:

- alacritty_terminal 0.26.0 (Apache-2.0) as a more faithful emulator.
- expectrl 0.9.0 (MIT), rexpect 0.7.1.
- termlens 0.11.4 and testty 0.16.2: young, low download counts, treat
  as unproven.
- microsoft/tui-test 0.1.0-beta.5: MIT, mid-rewrite.
- charm vhs 0.12.1: for docs and GIFs, not assertions.
- tmux-driven smoke tests (`send-keys`, `capture-pane -p -e`), and the
  same against zellij for the primary chain.

**Recommended**: own a small harness of about 200 lines on portable-pty
and vt100.

**Determinism rules:**

- Fixed size.
- Explicit env: `TERM`, `COLORTERM`, `LANG=C.UTF-8`, `TZ=UTC`, `HOME`
  set to a temp directory.
- `--no-query`, or a harness that answers DA1.
- Wait for a screen predicate, never sleep.
- Use synchronized-output brackets as frame boundaries.
- No wall-clock content in the UI.
- Extra tests for suspend/resume (send SIGTSTP/SIGCONT to the child),
  resize (pty resize), and a fragmented-input test that feeds escape
  sequences one byte at a time.

---

## 10. Legacy terminals and tiering

Neither crossterm nor termion consults terminfo; both emit fixed
xterm/ANSI sequences. termwiz can drive terminfo. Switching is not
recommended: terminfo entries for modern terminals are often missing on
remotes, and capability handling in our own layer is simpler [I].

| Terminal | What breaks |
|---|---|
| xterm | Nothing significant. Truecolor yes; OSC 52 is off by default (`allowWindowOps`) [U for current defaults]; no kitty keyboard. |
| Linux console (`TERM=linux`) | 256 and 24-bit colour are "shoehorned into 16 basic colors" (8 for background). Italic, underline and dim are "simulated with color" [V console_codes(4)]. Small glyph repertoire. Mouse only through gpm, so treat as none. No OSC 52, OSC 8 or bracketed paste. Alternate screen on recent kernels is [U]. |
| VT100 / VT220 class | No colour, mouse or alternate screen. Unknown private modes should be ignored. UTF-8 box drawing is unusable, so use ASCII. Bold, underline and reverse work. Not tested on hardware [U]. |
| GNU screen | Truecolor and OSC 52 behaviour [U]. |
| `TERM=dumb` or stdout not a tty | No TUI at all. |

**Glyph sets**: `unicode` / `basic` / `ascii`, chosen from the locale
(`LC_ALL`, then `LC_CTYPE`, then `LANG`, containing UTF-8) and TERM,
with an override.

**NO_COLOR**: crossterm honours it internally [V]. Also handle it in the
theme so emphasis survives as bold, underline and reverse.

**Capability struct**, each field with a CLI/config override: colour
depth, italic, underline style, strikethrough, mouse, alternate screen,
bracketed paste, OSC 52, OSC 8, unicode level, keyboard protocol,
synchronized output.

| Tier | Terminals | Gets |
|---|---|---|
| A | kitty and other modern terminals, direct or through ssh/et | Truecolor, all attributes, mouse, OSC 52, OSC 8, optional kitty keyboard, images later |
| B | xterm-256color, tmux, zellij, mosh | 256 or truecolor as detected, mouse, OSC 52 where permitted, no dependence on undercurl, strikethrough or images |
| C | Linux console, vt100/vt220, 16-colour | 16/8 colours or mono, ASCII or basic glyphs, keyboard only, no clipboard or hyperlinks, alternate screen optional |
| D | dumb, or non-tty | Plain `cat`-like output, optional ANSI with `--color=always`, no interaction |

---

## 11. Portability

| Platform | Stack status | Suspend | Clipboard fallback | Local IPC | Recommendation |
|---|---|---|---|---|---|
| Linux x86_64 / aarch64 (Ubuntu, Arch, SUSE) | Full | Yes | OSC 52, wl-copy/xclip, arboard | Unix socket in `$XDG_RUNTIME_DIR` | First-class; CI on glibc and static musl |
| macOS (aarch64) | Full | Yes | pbcopy, arboard, OSC 52 | Unix socket in `$TMPDIR` | First-class; CI |
| WSL | Same as Linux | Yes | OSC 52, `clip.exe` | Unix socket | Covered by Linux |
| Windows (Windows Terminal / ConPTY) | crossterm supports it | No SIGTSTP; make the key a no-op with a message | arboard, OSC 52 | Named pipe | Best-effort; build and smoke test in CI |
| FreeBSD / OpenBSD | Expected to build; crossterm CI coverage [U] | Yes | xclip, OSC 52 | Unix socket | Best-effort; build only |

**macOS caveat**: `/dev/tty` cannot be polled with kqueue (crossterm
#500, mio #1377). A pager reading piped stdin must take keys from the
tty, so use crossterm's `use-dev-tty` feature. It has its own bug:
`poll(Duration::ZERO)` can return false incorrectly (#839). [V issue
titles]

**IPC**:

- `interprocess` 2.4.4 (0BSD OR Apache-2.0, MSRV 1.75) abstracts Unix
  sockets and named pipes [V].
- Rust std's Windows AF_UNIX support is still unstable
  (`windows_unix_domain_sockets`, rust-lang/rust #150487) [V as of
  search results].
- Mind the `sun_path` limit of about 104-108 bytes.

**Paths**: `Path`/`OsStr` throughout, lossy only for display,
percent-encode `file://` URLs for OSC 8 and include the hostname.

**Builds**:

- Keep the dependency tree free of C libraries. Avoid libchafa and
  oniguruma; prefer pure-Rust regex.
- cargo-zigbuild 0.23.4 (MIT, 2026-09-02).
- cargo-dist 0.32.0 (2026-05-21; 0.33.0-prerelease.1 on 2026-09-10).
- `cross` 0.2.5: the last crates.io release is 2023-02, so treat as
  stale.
- [V versions]

**Channels**: `cargo install` / binstall, GitHub Releases with static
musl tarballs and checksums, AUR (`codeless` and `codeless-bin`),
deb/rpm, Homebrew tap, Nix flake. Tool versions for cargo-deb and
cargo-generate-rpm are [U].

**Crate name**: `codeless` is currently unregistered on crates.io [V].

**Isolation rule**: all `cfg(unix)`/`cfg(windows)` code lives in
`platform/{signals, tty, clipboard, ipc, paths}` behind traits. Nothing
else uses `cfg`.

---

## Compatibility matrix

Y = works, C = needs configuration, P = partial, N = no, ? = unverified.

| Feature | kitty | ssh in kitty | et in kitty | tmux 3.7 | zellij 0.45 | mosh 1.4.0 | xterm | Linux console | vt100 class |
|---|---|---|---|---|---|---|---|---|---|
| Truecolor | Y | Y (env not forwarded) | Y (env not forwarded) | C (RGB feature) | Y | Y | Y | N (mapped to 16) | N |
| 256 colour | Y | Y | Y | Y | Y | Y | Y | N (mapped to 16) | N |
| Italic | Y | Y | Y | Y | Y | Y | Y | P (as colour) | N |
| Strikethrough | Y | Y | Y | Y | Y ? | N | Y | N | N |
| Undercurl / underline colour | Y | Y | Y | C (Smulx) | P | N | N ? | N | N |
| SGR mouse | Y | Y | Y | Y (`mouse on`) | Y | Y | Y | N | N |
| Shift-drag native select | Y | Y | Y | P (includes borders) | P (whole screen) | Y | Y | n/a | n/a |
| OSC 52 write | Y | Y | Y | C (`set-clipboard on`) | Y | P (`c` only) | C ? | N | N |
| OSC 8 | Y | Y | Y | C/Y | Y | N (master only) | N ? | N | N |
| Kitty keyboard | Y | Y | Y | N (csi-u extended keys only) | P (flag 1) | N | N | N | N |
| Images | Y | Y (slow) | Y (slow) | C/P (passthrough) | Y (≥ 0.45.0) | N | P (sixel if built) | N | N |
| Alternate screen | Y | Y | Y | Y | Y | Y | Y | ? | N |
| Bracketed paste | Y | Y | Y | Y | Y | Y | Y | N | N |
| Ctrl-Z suspend | Y | Y | Y | Y | Y (not as pane command) | Y | Y | Y | Y |
| Survives network drop | n/a | N | Y (replay) | Y (detach) | Y (detach) | Y (state sync) | n/a | n/a | n/a |
| Query replies (DA1) | Y | Y, round trip | Y, round trip | Y, local | Y, local (colour queries forwarded) | Y, server side ? | Y | Y ? | Y |

---

## Sources

- crates.io API for all crate versions, licenses and MSRVs
- https://github.com/ratatui/ratatui/releases
- https://raw.githubusercontent.com/ratatui/ratatui/main/BREAKING-CHANGES.md
- https://ratatui.rs/recipes/apps/terminal-and-event-handler/
- https://ratatui.rs/recipes/testing/snapshots/
- https://ratatui.rs/concepts/backends/comparison/
- https://github.com/crossterm-rs/crossterm (Cargo.toml, src/style.rs,
  issues #500, #839)
- https://github.com/helix-editor/helix/blob/master/helix-term/src/application.rs
- https://github.com/helix-editor/termina
- https://github.com/helix-editor/helix/issues/14392
- https://sw.kovidgoyal.net/kitty/keyboard-protocol/
- https://github.com/zellij-org/zellij (CHANGELOG.md,
  zellij-utils/assets/config/default.kdl, zellij-utils/src/data.rs,
  zellij-utils/src/vendored/termwiz/input.rs, zellij-client/src/lib.rs,
  zellij-server/src/panes/grid.rs,
  zellij-server/src/panes/terminal_pane.rs)
- Zellij issues #4157, #4453, #4509, #3723, #4320, #5606
- https://zellij.dev/documentation/compatibility.html
- https://zellij.dev/documentation/options.html
- https://zellij.dev/news/nested-sessions-kitty-graphics-new-ui/
- https://zellij.dev/news/colliding-keybinds-plugin-manager/
- https://raw.githubusercontent.com/tmux/tmux/master/CHANGES
- https://github.com/tmux/tmux/pull/5615
- https://github.com/tmux/tmux/wiki/Clipboard
- https://github.com/mobile-shell/mosh/releases
- https://github.com/mobile-shell/mosh/pull/1104
- https://github.com/mobile-shell/mosh/issues/1090
- https://github.com/mobile-shell/mosh/commits/master
- https://github.com/andrius/mosh-termux
- https://eternalterminal.dev/howitworks/
- https://github.com/MisterTea/EternalTerminal
  (src/terminal/SshSetupHandler.cpp, TerminalClient.cpp, release
  et-v7.0.0)
- https://github.com/ratatui/ratatui-image
- https://man7.org/linux/man-pages/man4/console_codes.4.html
- https://github.com/rust-lang/rust/issues/150487
- https://github.com/microsoft/tui-test
- https://github.com/axodotdev/cargo-dist/releases
