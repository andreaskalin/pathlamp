# Capabilities from the environment

As a user on a remote machine
I want codeless to work out what my terminal can do from environment
variables I control, without waiting on the terminal to answer
so that the first screen I see over a slow or stale connection is
already correctly styled.

## Refinement

* The `Caps` struct, owned by `codeless-term`: colour depth, italic,
  underline style, strikethrough, mouse, alternate screen, bracketed
  paste, OSC 52, OSC 8, unicode level, keyboard protocol, synchronised
  output. Every field is independently overridable.
* Fill order in this milestone: user override (CLI flag or config),
  then environment. Terminal queries (milestone 2) upgrade the same
  struct later; nothing here assumes queries exist.
* Colour depth from environment: `NO_COLOR` forces none; `COLORTERM`
  containing `truecolor` or `24bit` forces RGB; otherwise a `TERM`
  allow-list (`xterm-kitty`, `*-direct`, `alacritty`, `wezterm`,
  `foot*`, `xterm-ghostty`) forces RGB; otherwise `TERM` containing
  `256color` gives 256; `linux`, `vt*`, `ansi` give 16 or mono; `dumb`
  gives none. This is steps 1-4 and 6-8 of the detection order in
  research section 5; step 5 (queries) is milestone 2's job and is
  not implemented here.
* **Never trust `COLORTERM` to be present or accurate.** Eternal
  Terminal and ssh do not forward it (research section 0, `[V]`), so
  `TERM=xterm-kitty` with no `COLORTERM` must still resolve to RGB via
  the allow-list, not fall back to 8 colours the way crossterm's own
  `available_color_count()` would (research section 5, `[V]`).
* Locale: `LC_ALL`, then `LC_CTYPE`, then `LANG`, checked for a UTF-8
  suffix, feeds the (later) glyph-set story; this story only stores
  the raw locale string on `Caps` for that story to consume.
* Command `term.caps` (layer 1, no session state) returns the current
  `Caps` plus, for every field, where its value came from
  (`override`, `env`, or `default`); `codeless caps` is a thin CLI
  wrapper around `codeless run term.caps` that prints it readably.
* Out of scope: anything that needs a reply from the terminal
  (queries, milestone 2); style degradation, which consumes `Caps`
  but is its own story.

## Acceptance criteria

- [ ] `TERM=xterm-kitty COLORTERM= codeless caps` reports RGB colour,
      sourced from `env` (the allow-list), not `default`.
- [ ] `TERM=xterm-256color` with no `COLORTERM` reports 256 colours.
- [ ] `NO_COLOR=1` reports no colour regardless of `TERM`.
- [ ] A CLI override (`--color=16`) reports that field sourced from
      `override` and takes precedence over both `TERM` and
      `COLORTERM`.
- [ ] `term.caps` is reachable through `codeless run term.caps` and
      returns valid JSON matching the `Caps` schema.
- [ ] `TERM=dumb` reports no colour and no styling capability.

## Execution notes

* **Crates:** codeless-term, codeless-core (command registration),
  codeless (`codeless caps` CLI alias).
* **Commands:** term.caps.
* **Depends on:** pty-harness.
* **Model:** sonnet.
