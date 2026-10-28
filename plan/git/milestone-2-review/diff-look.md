# How a diff looks

As a reviewer of agent-written code
I want added and removed lines to stand out while their code keeps its
syntax colours
so that I read a diff with the same clarity as the file, and still see
at a glance what changed.

## Refinement

* Split out of diff-document on 2026-10-28, when the milestone was
  adjusted against the code: the document and the command are that
  story's; this one is the theme and the drawing.
* The theme: `diff.added` and `diff.removed` get a background colour
  in both built-in themes (a dim green and a dim red on `dark.toml`,
  pale ones on `light.toml`), `diff.hunk` and `diff.meta` a foreground
  colour (cyan and bold, as git colours them), `diff.context` the
  plain text style. The marker column of a changed line (`+`, `-`) is
  in the line's colour as foreground, so a terminal with no colour
  still shows what a line is by its marker.
* The tui's `tokens::paint` (`crates/codeless-tui/src/tokens.rs`)
  replaces a cell's style with the token's. On a run whose class is
  `diff.added` or `diff.removed` it keeps the run's background and
  takes the token's foreground and attributes, the way the
  `cursor.line` overlay keeps a run's own style under its modifiers.
  Every other run is painted as today.
* `codeless render --color` of a diff document shows the same: the
  binary's renderer goes through the same layout and theme.
* Degradation is `codeless-term`'s as for any style: a 16-colour tier
  gets the nearest colours, a tier without background colour draws
  the marker and the foreground only. No new mechanism.
* Out of scope: the diff document itself (diff-document) and the
  normal view's marks (gutter-marks).

## Adjusted (2026-10-28, against the code)

* Written as part of the adjustment; the milestone's question 2 is
  its design. What exists: the theme files
  `crates/codeless-theme/themes/dark.toml` and `light.toml`, the class
  list `src/classes.rs::ELEMENT_CLASSES` (its test requires every
  class styled), `Style { fg, bg, ... }` with a background already
  (`src/style.rs`); the tui's `tokens::paint` and the `cursor.line`
  overlay in `crates/codeless-tui/src/style.rs`; `codeless render`
  in `crates/codeless/src/render.rs`; the term crate's degradation
  tests (`crates/codeless/tests/render_source_color.rs` is the
  pattern for a colour test of the binary).
* **Files touched:** `crates/codeless-theme/themes/dark.toml`,
  `light.toml`, `crates/codeless-tui/src/tokens.rs`,
  `crates/codeless-tui/src/style.rs`, tests in
  `crates/codeless-tui/tests/` (a diff document built through
  `codeless_git` directly, no git needed) and
  `crates/codeless/tests/render_diff_color.rs` (new).
* **Split roles:** none (colours and a painting rule; nothing of
  git's text is new to the terminal).
* **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] In both built-in themes `diff.added` and `diff.removed` resolve
      to a style with a background colour, `diff.hunk` and `diff.meta`
      to a foreground colour, and `diff.context` to the plain style.
- [ ] `view.render` with colour of a diff document whose added line
      holds a keyword draws the keyword's cells with the token's
      foreground and the `diff.added` background, and the line's `+`
      cell in the `diff.added` foreground.
- [ ] A token on a context line is drawn exactly as on a source
      document's line (no background).
- [ ] `codeless render --color` of the same document gives the same
      styles; with `TERM=dumb` the marker column is still there and no
      colour is emitted.

## Execution notes

* **Crates:** codeless-theme, codeless-tui, codeless (a test).
* **Commands:** none.
* **Depends on:** diff-document.
* **Model:** sonnet.
