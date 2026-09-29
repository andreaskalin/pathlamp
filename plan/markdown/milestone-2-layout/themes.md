# Themes

As a maintainer
I want built-in dark and light themes, defined as class-to-style
mappings in TOML
so that I can ship a look that matches markless and let anyone
override it without touching code.

## Refinement

* `codeless-theme` maps element classes — `heading.1` through
  `heading.5`, `code.inline`, `code.block`, `link`, `alert.note` and
  the rest introduced by this milestone's own stories — to abstract
  styles: a colour role plus modifiers (bold, underline, italic,
  strikethrough), never a concrete RGB value or an escape code.
  Degradation to what the terminal can actually show happens once,
  later, in `codeless-term`.
* Two built-in themes ship: `dark` and `light`. `dark` matches
  markless's documented heading colours (H1 cyan, bold and
  underlined; H2 green bold; H3 yellow bold; H4 blue bold; H5
  magenta bold; inline code bold red; links underlined light blue,
  `research/markless.md` section 5). markless documents only a
  dark-background palette, so `light`'s colours are this track's own
  new choice, not a port.
* Theme files are TOML; this story defines the file's own schema and
  parsing inside `codeless-theme`, with the two built-ins as the
  fallback when no user theme is configured. Loading a theme file
  from user configuration is `codeless-config`'s job, in another
  track; this story only needs the schema to exist.
* Foreground colour only, in every style this crate can produce —
  never a background colour — an explicit, permanent rule ported
  from markless.
* The foreground readability adjustment is ported from markless's
  `adjust_fg_for_background` with attribution (MIT copyright comment
  plus a `THIRD-PARTY.md` entry): on dark backgrounds, luma is
  compressed toward 175 at ratio 0.45; on light backgrounds, bright
  colours are scaled by 0.42.
* Token classes (`token.keyword`, `token.string`, …) are explicitly
  out of scope: that taxonomy does not exist until the
  `highlighter-trait` story, in milestone 4, defines it. That story
  extends these same built-in theme files with a mapping for every
  token class it introduces, reusing this story's schema and
  foreground-only rule unchanged — say so there too.
* These built-in themes must already cover every element class a
  reader sees by the end of this milestone, since the terminal UI's
  own first, phase-1 milestone draws documents through a theme from
  the start, not once highlighting arrives in phase 3.

## Acceptance criteria

- [x] The built-in `dark` theme maps `heading.1` to a style using
      cyan, bold and underline, matching markless's H1 treatment.
- [x] The built-in `dark` theme maps `heading.2` through `heading.5`
      to green, yellow, blue and magenta respectively, each bold,
      matching markless.
- [x] No style in either built-in theme sets a background colour
      field.
- [x] A user TOML theme file overriding one element class's style
      loads and produces that overridden style, leaving every other
      class at the built-in default.
- [x] The foreground adjustment applied to a dark-background style
      compresses luma toward 175 at ratio 0.45, matching the ported
      formula, verified against known input/output pairs.

## Execution notes

* **Crates:** codeless-theme, codeless-model.
* **Commands:** none.
* **Depends on:** layout-core, headings-and-spacing, lists,
  quotes-and-alerts, code-frames.
* **Model:** sonnet.
