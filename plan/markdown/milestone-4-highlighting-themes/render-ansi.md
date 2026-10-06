# Coloured rendering

As a script author
I want `codeless render` to emit ANSI colour when asked, respect
`NO_COLOR`, and always keep emphasis as bold or underline
so that piping a rendered document into another tool behaves the
way any well-behaved Unix command does.

## Refinement

* Extends the `render-plain` story's `codeless render` with
  `--color=auto|always|never`. This is the existing global `--color`
  (the env-caps depth override), which now takes
  `auto|always|never|none|16|256|rgb` (decision P41): `always` is
  colour even when piped, at the detected depth but at least 16, and
  beats `NO_COLOR` and a monochrome `TERM`; `never` is no escape
  sequences at all; a depth value is `always` at that depth, `none`
  keeping attributes only. `auto` follows `codeless-term`'s
  existing capability-detection order: user override, `NO_COLOR`,
  `COLORTERM`, the `TERM` allow-list, query results, `TERM`
  containing `256color`, `linux`/`vt*`/`ansi`, then `dumb`.
* `NO_COLOR` (any non-empty value) disables colour entirely, but
  modifiers are independent of colour and are not suppressed:
  emphasis still renders as bold, strong as bold, links as
  underline, matching the milestone demo.
* Degradation itself (RGB to 256 to 16 to mono; undercurl to plain
  underline; italic to none or underline; strikethrough to
  `~text~`) is `codeless-term`'s existing job, per the hard rule that
  only `codeless-term` writes escape sequences. This story routes
  the theme styles resolved in milestone 2, now including the token
  classes from `highlighter-trait`, through that existing
  degradation path for the chosen `--color` mode — it does not
  reimplement degradation here.
* `codeless render` writes ANSI SGR sequences directly to stdout as
  a transient core (no socket, no UI); it does not use the
  alternate-screen or raw-mode setup the interactive TUI uses.

## Acceptance criteria

- [x] `codeless render README.md --color=always` emits ANSI SGR
      colour codes for a heading, even when stdout is not a tty.
- [x] `codeless render README.md --color=never` emits no ANSI escape
      sequences.
- [x] `NO_COLOR=1 codeless render README.md` emits no colour codes,
      but the attributes stay: strong renders as bold, links as
      underlined, emphasis as italic where the terminal has italic
      (the themes make emphasis italic; Andreas, 2026-10-06).
- [x] `--color=auto` piped to a non-tty (`| cat`) produces the same
      output as `--color=never`.
- [x] `TERM=vt100 codeless render README.md --color=always` and
      `NO_COLOR=1 ... --color=always` emit colour codes (at least 16
      colours); `--color=256` colours piped output at depth 256 (the
      built-in themes use named colours, which pass unchanged; an RGB
      style becomes `38;5;N`, unit-tested).
- [x] A vt100-based test asserts that `--color=always` output for a
      fixture containing a highlighted code block produces
      well-formed SGR sequences around the expected token spans.

## Execution notes

* **Crates:** codeless-layout, codeless-theme, codeless-highlight,
  codeless-term, codeless-core, codeless.
* **Commands:** `codeless render` CLI flag `--color` (new).
* **Depends on:** syntect-highlighter, markdown/milestone-2,
  term/milestone-1.
* **Model:** sonnet.
