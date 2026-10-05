# Milestone 2 — Capabilities

Goal: know what the terminal can do, including through a multiplexer
and over a slow link, and upgrade the capabilities detected from the
environment (milestone 1) once the terminal itself has answered.
Style degradation already exists from milestone 1 and needs no change
here: it keeps degrading against whatever `Caps` it is given.

Phase: 3
Depends on: term/milestone-1.

Demo:
```
codeless caps                       # what was detected, and from where
TERM=xterm-kitty COLORTERM= codeless caps | grep truecolor
TERM=vt100 codeless render README.md --color=always
```

## Design notes (apply to all stories)

* Query strategy as research section 0: render at once from the
  environment; send one batch ending with DA1 as the fence; upgrade
  when replies arrive; deadline 1000 ms, configurable; `--no-query`.
* Late replies are parsed and swallowed. They must never become
  keystrokes. Input is drained before exit.
* Through zellij, colour queries (OSC 10, 11, 4) are forwarded to the
  host and take a full network round trip; zellij issue 5606 reports
  20 to 40 ms per query and stalls.
* A negative XTGETTCAP reply for `RGB` or `Tc` does not mean "no true
  colour". zellij answers negatively for almost everything.
* Colour detection order as research section 5, completing what
  `env-caps` (milestone 1) started: user override, `NO_COLOR`,
  `COLORTERM`, the `TERM` allow-list, query results, `TERM` containing
  `256color`, `linux`/`vt*`/`ansi`, `dumb`.

## Stories

* [x] [Terminal queries](milestone-2-capabilities/query-engine.md) — 8 pts
* [ ] [Colour depth detection](milestone-2-capabilities/colour-detection.md) — 3 pts
* [ ] [Glyph sets](milestone-2-capabilities/glyph-sets.md) — 3 pts
* [ ] [Light or dark background](milestone-2-capabilities/background-detection.md) — 2 pts

Total: 16 pts
