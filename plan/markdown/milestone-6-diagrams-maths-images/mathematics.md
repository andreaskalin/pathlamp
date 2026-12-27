# Block formulas are drawn

As a reader of documents with formulas
I want a block formula in TeX shown as mathematics
so that I can read it without translating the markup in my head.

## Refinement

* Second in the order of wishes: one of Andreas's projects needs it. The
  first story that puts a picture on the screen, so it builds what the
  later ones use: room in the layout, and the client that fills it.
* `pathlamp-draw` turns TeX into an SVG with `mathra` 1.12, strict mode,
  and the SVG into a bitmap with `resvg`, without its text feature. Both
  of resvg's ways to open other files are switched off.
* A `$$…$$` right under a line of text, with no empty line between, is a `math`
  span of that paragraph and not a block (formulas-in-the-model). It stands on
  lines of its own, and is common: it is drawn here as a block is. A formula may
  be empty (`$$ $$`): it shows as it is written.
* Limits, since mathra has none on these: 4 kB of source, a bitmap no
  larger than 4096 × 4096 pixels. The TeX size follows the cell height.
* The formula is drawn in the theme's text colour on nothing, and drawn
  again when the theme changes.
* Layout is given the size in cells and reserves empty rows. Its result
  says where each picture lies. A formula wider than the text is scaled
  down to it, but not below half size: then the source is shown.
* The client places what is inside the document area. It cuts a picture
  at the edges of the area, at an open pane and round an overlay (prompt,
  help, finder).
* The cursor steps over a drawn block as one row; `=` shows the source.
* **Where no picture can be shown, and in the source view, the TeX has
  LaTeX's syntax colours** (Andreas, 2026-12-26).
* **Licences** (P120). mathra 1.12.0 embeds a subset of STIX Two Math under
  OFL-1.1. That licence allows a font to be bundled with software, on
  these terms: its copyright notice and licence text come with every
  copy, the font is not sold by itself, it stays under OFL, and a changed
  one does not use the reserved name ("TM Math"; the subset has no name
  in its name table). Read in the package 2026-12-26:
  * The exception in `deny.toml` is for `mathra` by name, not for OFL.
  * The font's licence lies in `fonts/`, not at the top of the package,
    and the package has **no text of its own MIT or Apache licence**. Both
    must be in `--acknowledgements`; the second is taken from its
    repository.
  * Its features `latin-modern` and `emoji` stay off: other fonts, with
    licences of their own.
* **Contract (the orchestrator, before dispatch):** pictures in the
  layout options and result; `doc.draw … as=svg`; the cargo feature
  `pictures`, on by default.

## Acceptance criteria

- [ ] `doc.draw as=svg` of a fraction, roots, a matrix, aligned equations,
      sums, cases and `\ce` returns an SVG that holds no text element and
      no reference to a file or address.
- [ ] Wrong, unknown, endless and oversized TeX returns a reason within
      100 ms and shows its source (property test: never a panic).
- [ ] In a terminal with pictures the formula takes its rows and the bytes
      place it there; without them the source is shown.
- [ ] Scrolled half out at the top and at the bottom, beside an open pane
      and under the prompt, no part of the picture is placed outside its
      room (property test over scroll positions and overlays).
- [ ] After a resize, a new cell size or a new theme the old picture is
      gone and the new one has the right size and colour.
- [ ] `--acknowledgements` holds the STIX copyright notice, the whole OFL-1.1
      and mathra's own licence with its copyright line; a test looks for
      them.
- [ ] A formula that is not drawn has LaTeX's syntax colours.
- [ ] The build with `--no-default-features` has no picture crate.

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-layout, pathlamp-core,
  pathlamp-tui, pathlamp (the feature).
* **Depends on:** picture-output, formulas-in-the-model, mermaid-source.
* **Commands:** `doc.draw` (adds `as=svg`).
* **Split roles** (P100).
* **Model:** opus.
