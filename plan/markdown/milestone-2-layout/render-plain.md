# Plain rendering

As a script author
I want to render any file to plain text at a chosen width and glyph
set from the command line or through `view.render`
so that I can see and script against a document's layout without a
terminal UI running.

## Refinement

* `codeless render FILE --width N --glyphs SET` is the transient-core
  CLI mode from `docs/architecture.md`'s process-mode table: it
  parses, lays out and writes plain text to stdout, with no socket
  and no UI.
* `view.render` (layer 3) drives the identical layout call for the
  virtual client in headless mode, so the same output is reachable
  both as a standalone CLI call and from a running session's command
  API.
* `--glyphs` accepts `unicode`, `basic` or `ascii`, defaulting to
  `unicode`.
* Colour is explicitly out of scope: this story is plain text only.
  `--color` and ANSI output are the `render-ansi` story, in
  milestone 4.
* Snapshot tests (insta) cover every fixture from this milestone's
  stories — headings, lists, quotes, alerts, code frames, wrapping —
  in combination, at widths 40, 80 and 120.
* Per the process-mode table, piping `codeless FILE` to a non-tty
  stdout, or running under `TERM=dumb`, follows this same plain-text
  path, so `codeless FILE | cat` behaves like
  `codeless render FILE`.

## Acceptance criteria

- [ ] `codeless render FILE --width 80` prints the laid-out document
      as plain text to stdout with exit status 0.
- [ ] `codeless render FILE --width 40 --glyphs ascii` uses only
      ASCII box-drawing characters, verified against a fixture
      containing a code block.
- [ ] The layout call behind `codeless render` is one function the
      virtual client can call too. (`view.render` returning the same
      text through the dispatcher moved to tui/milestone-1
      `document-view`, which owns `view.render`.)
- [ ] Snapshot tests cover every milestone-2 fixture at widths 40,
      80 and 120 columns.
- [ ] Piping `codeless FILE` to a non-tty stdout produces the same
      output as `codeless render FILE` at the inherited width.

## Execution notes

* **Crates:** codeless-layout, codeless-core, codeless.
* **Commands:** view.render (new); `codeless render` CLI mode (new).
* **Depends on:** layout-core, wrapping, headings-and-spacing, lists,
  quotes-and-alerts, code-frames.
* **Model:** sonnet.
