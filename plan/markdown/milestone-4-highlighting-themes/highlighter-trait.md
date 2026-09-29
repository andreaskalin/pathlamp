# Highlighter interface

As an implementer of a later story
I want a `Highlighter` trait, a fixed token class taxonomy and
language resolution from fence info strings
so that any highlighting backend, now or later, can be swapped in
behind one interface.

## Refinement

* Define a `Highlighter` trait in `codeless-highlight` (a pure
  crate, no I/O): given a language id, code text and optional carried
  state from a previous call, it returns spans classed from a fixed
  `token.*` taxonomy — `token.keyword`, `token.string`,
  `token.comment`, `token.function`, `token.type`, `token.number`,
  `token.operator`, `token.constant`, `token.attribute`.
* This taxonomy is added to the built-in theme files the `themes`
  story shipped in milestone 2 (`codeless-theme`), as a mapping for
  every token class, reusing that story's TOML schema and
  foreground-only, no-background rule unchanged. This story does not
  touch element classes (`heading.*`, `code.block`, …) — only
  introduces and maps the `token.*` set.
* Language resolution: a fence info string (`` ```rust ``) maps to a
  language id via an alias table (`rs`/`rust`, `js`/`javascript`,
  `py`/`python`, `sh`/`bash`/`shell`, and similarly common aliases).
  An unrecognised info string resolves to "no language" — plain
  text, not an error.
* The trait's state parameter lets a stateful backend (syntect)
  resume mid-file; a stateless backend can ignore it. Passing no
  state means "start of block/file".
* No process-global state anywhere in this crate: every highlighter
  instance owns its own state, an explicit contrast with markless's
  `OnceLock` theme and background-mode globals.

## Acceptance criteria

- [ ] A `Highlighter` trait exists with a method taking language id,
      text and optional carried state, returning spans classed from
      the `token.*` set.
- [ ] The fence info string `rust` and its alias `rs` resolve to the
      same language id.
- [ ] An unrecognised fence info string resolves to "no language"
      rather than an error.
- [ ] A mock `Highlighter` implementation is exercised by a test that
      only classes from the fixed token taxonomy are accepted as
      valid output.
- [ ] A repository check (a test that scans `codeless-highlight`'s
      source) confirms no `OnceLock`, `static mut` or thread-local
      global exists in the crate.

## Execution notes

* **Crates:** codeless-highlight, codeless-model, codeless-theme.
* **Commands:** none.
* **Depends on:** markdown/milestone-2.
* **Model:** sonnet.
