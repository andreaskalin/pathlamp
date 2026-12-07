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

## Adjusted (2026-12-07, against the code)

* **Stale: there is no background colour anywhere.** The 2026-10-28
  section said the theme's `Style` "has a background already". It
  has not: `codeless_theme::Style` (`crates/codeless-theme/src/style.rs`)
  is `fg`, `bold`, `italic`, `underline`, `strikethrough`, `reverse`,
  and its comment says "themes still set no background"; the theme
  file schema rejects a `bg` key as an error (`src/lib.rs`, module
  documentation); the tui's `cell_style` sets no background and
  `theme_style` does not carry one; `codeless-term`'s SGR writer
  (`src/sgr.rs`) and `degrade` write foreground colours only. This
  is a rule, not a gap: markdown 2's themes story made it "an
  explicit, permanent rule ported from markless" (foreground colour
  only, never a background), and tui 10 noted it as the reason row
  shading is not available. Andreas's answer of 2026-10-31 to the
  milestone's question 2 (a background tint, P82) did not mention
  the rule, and nobody saw the conflict then. **Question 7 of the
  notes' re-check** asks him again; this story is blocked until he
  answers.
* **Stale: the change to `tokens::paint` is not needed.** Its painter
  (`crates/codeless-tui/src/tokens.rs::paint`) sets only a cell's
  foreground and modifiers and leaves the rest of the cell as it was
  drawn, so a background, if there were one, would stay under the
  tokens already. `crates/codeless-tui/src/style.rs` is not touched.
* **Stale: `codeless render --color` of a diff document.** `codeless
  render` opens files only; a diff document is derived. The binary's
  colour test goes; the tier without colour is tested on the virtual
  client as `crates/codeless-tui/tests/token_colours.rs` does ("not at
  all without colour"), with `token_colours_common`'s `styles_of`.
* **What the story is, with the recommended answer to question 7 (a:
  foreground only).** The theme and the tests, no code:
  * `diff.added.marker` and `diff.removed.marker`: the line's colour
    (green, red) and `reverse`, so the marker is a solid coloured
    cell, which a reader sees at a glance down the left edge; on a
    terminal without colour `reverse` still marks the cell and the
    `+` or `-` says which.
  * `diff.added`: the plain style, so the code of an added line is
    drawn like code (its tokens painted over it). `diff.removed`: red,
    with no tokens (diff-document leaves removed lines out of the
    highlighting units), as `git diff --color` draws a removed line.
  * `diff.context` and `diff.context.marker`: plain. `diff.hunk`:
    cyan; `diff.meta`: bold, as git colours them.
  * `diff.changed` is not this story's (gutter-marks adds it).
  With answer (b) (background tints), the original criteria stand and
  the work is larger: `bg` in `codeless_theme::Style` and the theme
  file schema, the tui's `cell_style` and `theme_style`, and
  `codeless-term`'s SGR writer, `degrade` (16 and 256 colours, none)
  and the frame's cell comparison. That is a story of its own of
  about 5 points in this milestone ("background colours", sonnet;
  `codeless-term` writes the sequences, so no hard rule moves), run
  beside changed-files, with this story at 3 after it.
* **Where the tests live.** `crates/codeless-tui/tests/diff_look.rs`
  (new): a fixture repository (`git_support::Repo`, included with
  `#[path]` as `tests/git_blame.rs` does; the tui has no dependency on
  `codeless-git`, so the 2026-10-28 note's "built through
  `codeless_git` directly" is not possible), `git.diff --wait`, then
  the cells' styles; `crates/codeless-theme`'s own test that every
  element class is styled in both themes.
* **Files touched now:** `crates/codeless-theme/themes/dark.toml`,
  `light.toml`, a theme test in `crates/codeless-theme/tests/`;
  `crates/codeless-tui/tests/diff_look.rs` (new);
  `docs/configuration.md` (the theme classes of a diff).
* **Split roles:** none (fixed styles; nothing of git's text is new
  to the terminal).
* **Points 3 → 2** with answer (a): the painting change is not needed
  and the binary test goes. With (b): 3, plus the new 5-point story.
* **Model:** sonnet (haiku would do for the theme lines; the tui test
  needs the fixture and the job).
* Question 7 answered 2026-12-07: (a), keep the foreground-only rule
  (P91 in `docs/decisions.md`). The story is no longer blocked by it.

## Acceptance criteria

- [ ] In both built-in themes `diff.added` and `diff.removed` resolve
      to a style with a background colour, `diff.hunk` and `diff.meta`
      to a foreground colour, and `diff.context` to the plain style.
      Corrected 2026-12-07, with answer (a) to question 7: no class
      has a background; `diff.added.marker` and `diff.removed.marker`
      resolve to green and red with `reverse`, `diff.removed` to red,
      `diff.added`, `diff.context` and `diff.context.marker` to the
      plain style, `diff.hunk` to a foreground colour and `diff.meta`
      to bold.
- [ ] `view.render` with colour of a diff document whose added line
      holds a keyword draws the keyword's cells with the token's
      foreground and the `diff.added` background, and the line's `+`
      cell in the `diff.added` foreground. Corrected 2026-12-07, with
      answer (a): on the virtual client's screen, the keyword's cells
      of an added line have the token's style, the line's `+` cell
      the `diff.added.marker` style, and every cell of a removed
      line's code the `diff.removed` style.
- [ ] A token on a context line is drawn exactly as on a source
      document's line (no background).
- [ ] `codeless render --color` of the same document gives the same
      styles; with `TERM=dumb` the marker column is still there and no
      colour is emitted. Corrected 2026-12-07: `codeless render` opens
      files only; at the virtual client's tier without colour the
      `+` and `-` are drawn, the marker cells are reversed, and no
      cell has a colour.

## Execution notes

* **Crates:** codeless-theme, codeless-tui (a test) (2026-12-07; was
  codeless-theme, codeless-tui, codeless).
* **Commands:** none.
* **Depends on:** diff-document.
* **Model:** sonnet.
