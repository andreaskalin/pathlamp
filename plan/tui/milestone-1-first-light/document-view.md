# Document view

As a reader
I want the document drawn the way markless renders it
so that I can read markdown exactly as I am used to, from the first
release.

## Refinement

* Layout comes from `codeless-layout`: `layout(document, width,
  options, glyphs) -> Layout` with `Line { runs, source, block }`
  (`docs/architecture.md`, "Layout"). `codeless-tui` turns each
  `Line`'s runs into ratatui spans through the theme's degraded
  styles; it does not compute wrapping or styling itself.
* Matches markless's look (`research/markless.md`, section 5):
  heading prefixes kept literally, with blank-line spacing and colour
  per level (H1 cyan bold underlined, H2 green bold, H3 yellow bold,
  and so on, resolved through `Caps` degradation, not hardcoded ANSI);
  inline code bold; links underlined; borderless tables with `│`
  separators and one divider under the header; framed code blocks
  (`┌ lang ─┐` … `└─┘`).
* The viewport (top line, height) is client state, not session state;
  `view.render` returns exactly what is on screen as text, which is
  what makes this testable without a terminal (`docs/architecture.md`,
  "Headless mode has a virtual client").
* Snapshot tests use ratatui's `TestBackend` with insta
  (`research/terminal-compatibility.md`, section 9). Its plain-text
  dump does not carry styles, so style/class mapping needs a separate
  assertion, not just a text snapshot.
* File content is sanitised before it reaches the terminal; a viewed
  file must never emit an escape sequence (`CLAUDE.md` hard rule).
  This story trusts `codeless-text`/`codeless-layout` to have already
  sanitised control characters, and must not reintroduce raw bytes
  when turning a span's text into a ratatui `Span`.
* Out of scope: the wide-table cascade and horizontal scroll
  (milestone 6); this story renders whatever `codeless-layout` already
  produced for the current width.

## Acceptance criteria

- [x] `view.render` on a virtual client of a fixed size, for a known
      markdown fixture, matches an insta snapshot with markless's
      heading, table and code-block layout.
- [x] Headings render with the class-based colours the active theme
      resolves and `Caps` degrades, tested at two capability levels
      (true colour and 16-colour) with different expected output.
- [x] A `TestBackend` snapshot of a fenced code block shows the
      `┌ lang ─┐` / `└─┘` frame.
- [x] Resizing the virtual client's width triggers a re-render whose
      `view.render` output re-wraps to the new width.
- [x] Opening a fixture file containing a literal ESC byte and calling
      `view.render` never emits that raw byte in the output.
- [x] `view.render` on a virtual client returns the same text as
      `codeless render` for the same file, width and glyphs (moved here
      from markdown/milestone-2 `render-plain`).

## Execution notes

* **Crates:** codeless-tui, codeless-layout (consumes), codeless-theme
  (consumes).
* **Commands:** view.render, view.info.
* **Depends on:** event-loop; markdown/milestone-2.
* **Model:** sonnet.
