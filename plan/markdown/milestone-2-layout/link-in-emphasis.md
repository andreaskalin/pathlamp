# A link looks like a link whatever is inside it

As a reader
I want every link to be drawn as a link
so that I can see what can be followed without asking for the hints.

## Refinement

* Found by Andreas reading `plan/README.md` (2026-10-11):
  `[**Core**](core/README.md)` is drawn bold and nothing else, while
  a plain link is blue and underlined. Reproduced with `codeless
  render --color always`: `[plain](a.md)` is `4;94` (underline,
  blue), `[**bold**](b.md)` only `1`, `[*em*](e.md)` only `3`,
  `` [`code`](d.md) `` only code's style; and the other way round,
  `**[inner](c.md)**` is a link and not bold.
* The cause: a run has one class, and `inline::walk`
  (`crates/codeless-layout/src/inline.rs`) gives it the innermost
  span's, so the enclosing one is lost. The run still knows its link
  (`Run::link`).
* **Decided by the orchestrator while Andreas was away; for him to
  revisit.** A run that belongs to a link is drawn with the link's
  decoration over its own class's style: the theme's `link`
  underline, and the `link` colour unless the class has a colour of
  its own that says what the text is (`code.inline` keeps its colour
  and is underlined). Bold, italic and strike of the class stay. So
  bold link text is bold, blue and underlined.
* The other direction: a link span inside emphasis, strong or strike
  keeps the enclosing class for its text instead of `link` (the link
  shows through the decoration above), so `**[inner](c.md)**` is
  bold, blue and underlined too. With no enclosing class a link's
  text is `link`, as today.
* One place decides the style of a run from its class and whether it
  is linked, used by the viewer and by `codeless render`
  (`codeless-theme`); neither reimplements it.
* Consequence to look at on the demo: the keys of the help's key
  sheet are code spans inside links, so they become underlined (their
  colour stays). No cell is added.
* Not changed: what a link's hyperlink (OSC 8) covers, the position
  map, the focused link's marking, images.
* As built: `Theme::resolve_run(class, linked)` in `codeless-theme`
  (colour: the class's own, else `link`'s; underline: `link`'s, else
  the class's; bold, italic, strike: the class's), used by the viewer's
  document painter and by `codeless render`. `inline::link_class` keeps
  emphasis, strong or strike for a link directly inside one. The
  directory pane is not changed (its runs have no links). No existing
  test or snapshot needed changing: they pin text. `codeless-layout`
  gained `codeless-theme` as a dev-dependency for the property test.

## Acceptance criteria

- [x] `codeless render --color always` of `[plain](a)`,
      `[**bold**](b)`, `[*em*](e)`, `` [`code`](d) ``, `**[inner](c)**`
      and `~~[struck](s)~~`: every link's text is underlined; all but
      the code span have the link colour; bold, italic and strike are
      kept; text outside links is as before.
- [x] The same in the viewer (`view.render` with styles, or the cell
      styles a test reads): each cell of a link's text is underlined,
      at every colour depth and under `NO_COLOR` (underline carries it
      where there is no colour).
- [x] A link that wraps over two rows is decorated on both; a soft
      break joined inside a link is too.
- [x] The position map and the plain text of a layout are unchanged:
      for the fixtures above, `view.render` without styles and
      `doc.text` are what they were.
- [x] The key sheet's rendered text at 80x24 is character for
      character what it was (styles aside).
- [x] Property test: for any markdown document, every run with a
      link is drawn underlined and no run without one gains an
      underline it did not have.

## Execution notes

* **Crates:** codeless-layout (`inline.rs`, the class a linked run
  keeps), codeless-theme (the style of a linked run), codeless-tui
  and codeless (use it).
* **Commands:** none.
* **Depends on:** themes, render-ansi (markdown 4), hyperlinks
  (term 3).
* **Model:** sonnet.
