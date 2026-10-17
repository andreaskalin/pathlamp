# Copying from inside a multiplexer goes both ways

As a reader attached to a zellij or tmux session, from the desk it was
started at or from a laptop far from it
I want `y` to land in the clipboard of the terminal I am sitting at
without naming a mechanism first
so that the default works at the desk and over et in one and the same
session, and mostly works for anyone else's setup too.

## Refinement

* Found by Andreas on the real chain (2026-10-13): kitty → Eternal
  Terminal → zellij → codeless, the zellij session started earlier
  on the desktop itself. `y` copied to the desktop's clipboard, not
  the laptop's: `auto` resolved to `native`, because the pane's
  environment, inherited from the session's start, had `DISPLAY=:0`
  and no `SSH_CONNECTION` or `SSH_TTY`. With `clip.policy
  policy=osc52` it worked. Inside a multiplexer the environment says
  where the session was started, not where the reader sits now (the
  stale-environment row of `docs/research/terminal-compatibility.md`,
  and the term track's "never trust the environment to be fresh").
  Andreas: "use a heuristic that gets it right in as many situations
  as possible"; it must work over et on a zellij started locally on
  the remote, and mostly work for other users with whatever setup
  they use.
* **The rule (P51; by the orchestrator at Andreas's request).** `auto`
  resolves by a pure function of the environment, in two steps:
  1. **Outside a multiplexer**, as built
     (`codeless_platform::clipboard::resolve`): `osc52` when
     `SSH_CONNECTION` or `SSH_TTY` is set, or on a Unix that is not
     macOS with neither `DISPLAY` nor `WAYLAND_DISPLAY`; else
     `native`.
  2. **Inside a multiplexer** (`ZELLIJ`, `TMUX`, or screen's `STY` set
     and not empty; an empty value counts as unset, as for the other
     variables) the environment is no evidence of where the reader
     is, so the copy goes **both ways**: OSC 52 to the terminal, and
     the native program as well when one would be used locally, that
     is when a display is set (`DISPLAY` or `WAYLAND_DISPLAY`) or the
     platform has a clipboard without one (macOS, Windows). The
     mechanism is named **`osc52+native`**. With no display on a
     Unix it is `osc52` alone. At the desk the native copy lands,
     and OSC 52 too where the terminal takes it: the same clipboard,
     the same text, so the race P44 warned of is between two writes
     of one text and is harmless. Attached from elsewhere, OSC 52
     reaches the terminal the reader sits at, and the native copy
     also lands on the machine the session runs on; accepted.
* `osc52+native` is also a value of the option `clipboard`, so a user
  can name it: `clip.policy policy=osc52+native`, `--set
  clipboard=osc52+native`, `clipboard = "osc52+native"` in a file.
  The explicit `osc52`, `native`, `command:<cmd>` and `off` are
  unchanged: one mechanism each, whatever the environment.
* **Outcome of the double copy** (today's rules in
  `crates/codeless/src/clip_commands.rs` and
  `crates/codeless-term/src/clipboard.rs`; the mechanisms in
  `crates/codeless-platform/src/clipboard.rs`):
  * **The cap applies once, to the text, before either leg**, as it
    does for every mechanism today (`clipboard::fit` runs before the
    native and the command mechanism as well as the OSC 52 one):
    above 74 994 bytes without `truncate` the copy is 1003
    `clip.too_large` and nothing is sent either way; with `truncate`
    both legs get the same cut text. `bytes` and `truncated` are
    those of that one text.
  * **The copy succeeds when either leg does.** A leg that failed
    while the other went is reported in the result's new optional
    field `failed`: `{mechanism, kind, message}`, the error that leg
    would have been as a mechanism of its own (`term.no_terminal`
    for OSC 52 with no terminal entered, `term.io` for a write that
    failed; `clip.native_missing`, `clip.native_spawn`). So a missing
    native program is not an error in the double case: OSC 52 still
    goes, and the result says the native leg did not.
  * **Both legs failed**: the error of the OSC 52 leg (1006
    `term.no_terminal` in a headless session or under `codeless
    run`; else 1004 `term.io`), with the native leg's failure in its
    `data` as `native: {kind, message}`. So a headless session with
    `ZELLIJ` and `DISPLAY` set and no native program fails as `osc52`
    does today, and one with a program succeeds through the program,
    with `failed` naming `osc52`.
  * **Order**: OSC 52 is written first, under the terminal lock as
    today, then the program is started; neither leg waits for the
    other, and the copy still never blocks the loop.
* `clip.policy` reports `mechanism: "osc52+native"` for the resolved
  and for the named case alike. Whether a program is found stays a
  matter of each copy, as today: the resolution does not look at
  `PATH`.
* **Where.** The environment detection is `codeless-platform`'s
  (`Signals` gains the three multiplexer variables, read as the
  others are; `resolve` returns a third `Mechanism`); the policy
  value is `codeless-config`'s `Policy`; the double copy is in
  `clip_commands.rs` (`Resolved`, `copy`); escape sequences are still
  written only by `codeless-term`. `codeless-term`'s `caps.rs` reads
  `TMUX` and `ZELLIJ` for the capabilities already and is not
  changed.
* The existing clipboard tests remove `SSH_CONNECTION`, `SSH_TTY`,
  `DISPLAY` and `WAYLAND_DISPLAY` and set their own; they must remove
  `ZELLIJ`, `TMUX` and `STY` too, or the suite run inside zellij or
  tmux (Andreas's chain) sees a multiplexer in every `auto` test.
* tmux passes OSC 52 from a pane program only with `set-clipboard
  on`; zellij passes it unless `copy_command` is set in its
  configuration, when the command runs where zellij runs. Neither can
  be detected from a pane.
* **The guide's clipboard section** (`docs/configuration.md`) is
  rewritten for the rule: the table of values with `osc52+native`,
  how `auto` decides in two steps, why the environment inside a
  multiplexer is stale (it is the session's start, not the reader),
  the two multiplexer notes above, and what the result says when one
  leg fails. Decision P44's "`auto` never writes to two places for
  one copy" goes from the guide; the milestone's design note on
  double writes is amended by P51.
* Contract: the rows of `clip.copy` and `clip.policy` in
  `docs/command-signatures.md` are written (P51).
* Out of scope: reading the clipboard; probing the terminal for OSC
  52 support; finding out from a pane which client is attached to
  the session (zellij has no query for it).

* **As built (2026-10-13):** `Signals` reads `ZELLIJ`, `TMUX` and
  `STY` (empty is unset); `resolve` returns a third `Mechanism`,
  `Osc52Native`, inside a multiplexer when a display is set or the
  platform is macOS or Windows, `Osc52` with no display on a Unix, and
  is as it was outside one. `Policy::Osc52Native` parses and displays
  as `osc52+native`; the option's description says so. `clip_commands`
  has `Resolved::Osc52Native`: `fit` once, then OSC 52 under the
  terminal lock, then the program, the two outcomes combined by the
  pure `both_ways` into `Sent.failed` (`mechanism`, `kind`, `message`)
  or, when both failed, the OSC 52 error with `data.native`. Decisions:
  `Sent` is also the `clip.copy` schema, so `failed` shows in the
  generated reference; the not-entered case under `codeless run` and
  in a headless session is the story's (`failed` names `osc52`, and a
  program found carries the copy). The property test of `resolve` is in
  `codeless-platform` (proptest as a dev-dependency there, already in
  the workspace); that explicit policies resolve to their own mechanism
  is checked over all 128 combinations of the seven variables in
  `clip_commands`' unit tests. The in-process "terminal entered" case
  is covered on a PTY (`tests/clip_both.rs`) rather than by entering
  the terminal inside a test process, which would write to its
  standard output. `sel.yank` needed nothing: it returns what
  `clip.copy` returns whole, so `failed` passes through. The native
  leg's missing-program message still says a copy "uses one mechanism
  and does not fall back"; as a `failed.message` it reads oddly but is
  the message that leg has alone, as the story defines.

## State 2026-10-13: merged, waits for the real-chain check

Verified by the orchestrator: red check 3 of 3, `cargo xtask ci`,
stress 10 of 10, mutants on the diff 28 (21 caught, 7 not viable), and
a walk through with a fake `xclip` (`native` locally; `osc52+native`
with `ZELLIJ` or `TMUX` and a display; `osc52` over ssh; `V y` in the
viewer under `ZELLIJ=0` says "copied 14 bytes" and the program had the
text). The story's box in the milestone is ticked when Andreas has
run the last criterion.

## Acceptance criteria

- [x] `resolve` as a pure function of a `Signals` value, a table:
      plain local with a display → `native`; `SSH_TTY` set → `osc52`;
      et as simulated (no ssh variables, no display) → `osc52`;
      zellij local with a display → `osc52+native`; zellij with ssh
      variables and a display → `osc52+native`; the same two with
      `TMUX` and with `STY`; macOS in a multiplexer with no display →
      `osc52+native`, macOS outside one → `native`; zellij with no
      display on a Unix → `osc52`; every variable set to the empty
      string is the plain-local row.
- [x] Property test: for any environment (each operating system, each
      variable absent, empty or some text) the explicit policies
      resolve to their own mechanism; `auto` inside a multiplexer
      always includes OSC 52 (`osc52` or `osc52+native`); outside one
      it is what the rule of 2026-10-10 gives.
- [x] `clip.copy` through `dispatch` with the policy `osc52+native`,
      the native program faked as `clip_native.rs` fakes it (a script
      on a scratch `PATH` that records its stdin), `DISPLAY` set: in a
      session with the terminal entered, the OSC 52 bytes are written
      and the fake received the text, and the result is `{bytes,
      truncated: false}` with no `failed`. With no program on `PATH`:
      success, `failed` is `native` / `clip.native_missing`. In a
      headless session with the fake: success, `failed` is `osc52` /
      `term.no_terminal`; with none: 1006 `term.no_terminal` with
      `data.native.kind` `clip.native_missing`.
- [x] Above the cap, `osc52+native` is 1003 and neither leg sends;
      with `truncate=true` both get the same 74 994 bytes and the
      result says so.
- [x] `clip.policy` under `auto` with `ZELLIJ` and `DISPLAY` set
      reports `mechanism: "osc52+native"`; `policy=osc52+native` is
      accepted and `config.get name=clipboard` gives it; `policy=osc52`
      in the same environment reports `osc52` and copies one way.
- [x] Black box on a PTY (`crates/codeless/tests/clip_policy.rs`'s
      harness): the viewer started with `ZELLIJ=0`, `DISPLAY=:0`, a
      `PATH` holding a fake `xclip` and the policy `auto`; `ctl
      clip.copy text=hello` makes the harness see exactly one OSC 52
      sequence with `c` and the base64 of `hello`, and the fake's
      stdin file holds `hello`.
- [x] Stability: the tests of osc52, clipboard-policy and
      native-clipboard pass with no change but the multiplexer
      variables removed from their environment; `sel.yank` passes
      `failed` through as it passes `bytes` and `truncated`.
- [x] ⚠️ Real chain, Andreas: kitty → et → zellij started locally on
      the remote → `y` → paste on the laptop; then sitting at the
      desktop in the same session → paste there. `codeless ctl
      clip.policy` in the pane reports `osc52+native`.

## Execution notes

* **Crates:** codeless-platform (`clipboard.rs`: `Signals`,
  `resolve`), codeless-config (`clipboard.rs`: `Policy`), codeless
  (`clip_commands.rs`; tests `clip_policy.rs`, `clip_native.rs`,
  `clip.rs`); `docs/configuration.md`.
* **Commands:** clip.copy (the double mechanism; `failed?` in the
  result), clip.policy (`osc52+native`).
* **Depends on:** osc52, clipboard-policy, native-clipboard.
* **Model:** sonnet: the two mechanisms exist and the rule is a table;
  nothing new is spawned or written to the terminal.

## Real chain (2026-10-17)

Andreas: `y` in a fresh viewer works in every environment he tried:
kitty → et → zellij, local kitty → zellij, and local kitty alone; the
paste arrives. `clip.policy` reported `osc52` in the zellij panes (no
`DISPLAY` there: the session was started over et, and zellij's panes
keep the environment the session started with) and `native` in local
kitty. Ticked on his word ("yank works in all envs").
