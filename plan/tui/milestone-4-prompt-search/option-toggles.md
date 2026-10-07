# Option toggles

As a reader
I want a single key to flip a display option and see the result at
once
so that I can turn line numbers on while reading a source file, the
way less's `-N` works, without opening the configuration file.

## Refinement

* No new command: `config.toggle name=<name>` (already catalogued,
  added by `core/milestone-3`'s options-registry story) flips a
  registered boolean display option. This story binds a key to it and
  wires the client-visible effect: a redraw and a status-line message
  naming the option and its new value, in the manner of less's runtime
  flag toggles (`research/web-and-navigator-ux.md`, B3).
* This story wires the key binding and demonstrates it with
  `name=view.line_numbers` for source-code documents: `codeless-layout`
  already accepts line numbers as a layout option independent of wide
  tables (`docs/architecture.md`, "Document model": "a source file …
  is a document of `line` blocks with token spans, with line numbers
  as a layout option"), so this is meaningful before wide-content
  support exists.
* `name=view.wrap` is explicitly out of scope here: the wrap-versus-
  scroll choice for wide tables and long code lines is its own
  command, `view.wrap`, added by `tui/milestone-6`'s `wrap-toggle`
  story — a dedicated command already in the catalogue, not one of
  the options this story's key binding covers.
* Keys (Andreas, 2026-10-07): `- N` in the less profile, as in less;
  `#` in the vi and emacs profiles, where `-` opens the directory pane.
* An unknown option name is error 1001 (`docs/command-signatures.md`;
  -32602 is a non-boolean option), not a silent no-op, so a
  typo in a key binding or a user command fails loudly.
* The toggle is per-session, not per-document: turning line numbers on
  applies to every source document opened afterwards, matching less's
  own `-N` behaviour (a runtime flag, not a per-file setting).
* Out of scope: line-number rendering for fenced code blocks inside
  markdown and any interaction with horizontal scroll — both are
  `tui/milestone-6`'s `line-numbers` story.

## Acceptance criteria

- [x] `dispatch("config.toggle", {name:"view.line_numbers"})` followed
      by `config.get name="view.line_numbers"` shows the value flipped
      from its default.
- [x] `view.render` on a source-code fixture shows a numbered gutter
      after the toggle and none before it.
- [x] A second `config.toggle` call with the same name flips it back,
      verified via `config.get`.
- [x] `dispatch("config.toggle", {name:"not_a_real_option"})` returns
      error 1001, and `config.list` shows no such option was added.
- [x] `keys.feed` for the bound toggle key produces the same
      `config.get` result as the direct dispatch, proving the key and
      the command take the same path.

## Execution notes

* **Crates:** codeless-tui (key binding, status-line message and
  redraw when the option changes).
* **Commands:** config.toggle (used, not added; added by
  `core/milestone-3`'s options-registry story).
* **Depends on:** core/milestone-3 (options registry).
* **Model:** haiku.
