# Glyph sets

As a reader
I want box-drawing and decorative characters to fall back to plain
ASCII on a terminal or locale that cannot show them
so that headings, rules and frames never render as broken boxes or
question marks.

## Refinement

* Three glyph sets, `unicode`, `basic`, `ascii`, stored on `Caps` as
  `caps.glyphs`. `unicode` uses full box-drawing and decorative
  characters, `basic` is a reduced set widely supported outside
  `TERM=linux`/`vt*`, `ascii` uses only 7-bit characters (`-`, `|`,
  `+`, `*`).
* Chosen from the locale string `env-caps` already stores (`LC_ALL`,
  then `LC_CTYPE`, then `LANG`, checked for a `UTF-8` suffix) and from
  `TERM`: a locale without UTF-8, or `TERM` in `linux`/`vt*`/`dumb`,
  forces `ascii`; otherwise `unicode` unless overridden.
* An override exists on the CLI and in configuration, independent of
  the automatic choice, consistent with every other `Caps` field.
* This story only decides the glyph set; it does not do the actual
  substitution of one glyph for another in rendered output. Layout
  and the theme's frame/rule rendering consume `caps.glyphs` as an
  input, the same way they consume colour depth after `degrade`; that
  consumption is not part of this story's scope.
* No terminal query is involved: unlike colour depth, the glyph set
  is decided entirely from the environment and overrides, so this
  story does not depend on `query-engine`.

## Acceptance criteria

- [x] `LANG=C TERM=xterm-256color codeless caps` reports `ascii` (no
      UTF-8 in the locale).
- [x] `LANG=en_US.UTF-8 TERM=xterm-256color codeless caps` reports
      `unicode`.
- [x] `TERM=linux` reports `ascii` regardless of locale.
- [x] `TERM=vt100` reports `ascii` regardless of locale.
- [x] A CLI override (`--glyphs=basic`) is reported with source
      `override` and takes precedence over the locale/`TERM`
      derivation.

## Execution notes

* **Crates:** codeless-term.
* **Commands:** term.caps.
* **Depends on:** term/milestone-1 (env-caps).
* **Model:** sonnet.
