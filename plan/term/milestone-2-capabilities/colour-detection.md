# Colour depth detection

As a reader
I want the right colour depth chosen automatically, in a sensible
order, on any terminal in the chain
so that a theme's colours look as close to intended as the terminal
allows, without me having to configure anything.

## Refinement

* Implements the full detection order from research section 5, in
  this exact precedence: (1) user override, (2) `NO_COLOR`, (3)
  `COLORTERM` containing `truecolor` or `24bit`, (4) `TERM` allow-list
  (`xterm-kitty`, `*-direct`, `alacritty`, `wezterm`, `foot*`,
  `xterm-ghostty`), (5) query results from `query-engine`, (6) `TERM`
  containing `256color`, (7) `linux`/`vt*`/`ansi` give 16 or mono, (8)
  `dumb` gives none. Steps 1-4 and 6-8 already exist from
  `env-caps` (milestone 1); this story adds step 5 and is the single
  place that owns the final, authoritative order.
* Step 5 only ever *upgrades* colour depth (for example a `TERM`
  guess of 256 becoming RGB once a query confirms it); it never
  downgrades a value that an earlier, higher-precedence step already
  fixed, since precedence is evaluated top to bottom and stops at the
  first step that produces a value.
* Do not use crossterm's own `available_color_count()`: it checks only
  `COLORTERM` and whether `TERM` contains "256", so `xterm-kitty` with
  no `COLORTERM` yields 8 colours through crossterm's logic, which is
  wrong for this chain (research section 5, `[V]` `style.rs`).
* The result is recorded on `Caps` with its source (`override`, `env`,
  or `query`), consistent with `env-caps`'s existing source tracking,
  so `codeless caps` can show exactly why a given depth was chosen.
* Out of scope: applying the colour depth to any actual style — that
  is `degrade` (milestone 1), which already runs against whatever
  `Caps` this story produces.

## Acceptance criteria

- [x] `TERM=xterm-kitty COLORTERM= codeless caps | grep truecolor`
      reports true colour, sourced from `env` (the allow-list step),
      matching the milestone's demo.
- [x] Harness test: a query reply that confirms RGB support upgrades
      a `TERM` value that only implied 256 colours (source becomes
      `query`).
- [x] Harness test: a user override for colour depth is never changed
      by a query reply, regardless of what the terminal answers.
- [x] `TERM=xterm-256color` with a query timeout (no reply) still
      reports 256 colours, not a downgrade.
- [x] A unit test enumerates the eight-step order against a table of
      documented (env, query) input pairs and expected outputs.

## Execution notes

* **Crates:** codeless-term.
* **Commands:** term.caps.
* **Depends on:** query-engine.
* **Model:** sonnet.
