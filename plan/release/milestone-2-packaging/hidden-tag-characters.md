# Text a reader cannot see is shown

As a reader of a file I may not trust
I want text hidden in invisible characters to show
so that a file cannot carry instructions an agent reads and I do not.

## Refinement

* **Found 2026-11-15** in ext 3's re-check (Fable, against the code):
  `codeless_text::sanitise` (`crates/codeless-text/src/sanitise.rs`)
  passes the Unicode tag characters `U+E0000`–`U+E007F`. Most
  terminals draw them as nothing, yet each maps one-to-one to an ASCII
  character, and language models read them ("ASCII smuggling"). A
  README can thus hold a sentence the reader never sees and an agent
  reading the same file does.
* **Decided by Andreas, 2026-11-15 (P86): as recommended.** a tag character becomes `U+FFFD`, as C1 controls and the
  bidi overrides do. The cost: the three subdivision flags (England,
  Scotland, Wales) are built from tag characters and lose their shape,
  showing a black flag and replacement characters. Alternative: show
  a run of tag characters as one visible marker that names the hidden
  ASCII (for example `⟦tag:ignore previous⟧`), which keeps the source
  mapping harder (one replacement per character is the rule today).
* Same review: ext 3's send body applies the same rule, so the two
  agree (ext 3 question 7(a)).
* **Split roles:** yes (sanitising): one agent writes the failing
  tests, a second implements. **Points:** 1. **Model:** opus for the
  tests, sonnet for the code.

## Acceptance criteria

- [x] Every tag character is replaced as decided; sanitising stays
      idempotent and the source mapping (`pieces`) keeps one
      replacement per character (property test).
- [x] The module's table in `sanitise.rs` lists them, and the hostile
      fixtures gain a file with hidden tag text.

## Execution notes

* **Crates:** codeless-text (`sanitise.rs`), fixtures.
* **Depends on:** none.

**Verified by the orchestrator, 2026-11-15:** split roles kept (the
implementation changed only `replacement()` in `sanitise.rs`); red 2 of
2; ci. Left for later, found by the test agent: `doc.parse` returns a
file's text raw in JSON on purpose, and the JSON writer (`wire.rs`
`encode`) escapes C1 and bidi characters but not tag characters; and
codeless-tui keeps its own lists of unsafe characters (`yank.rs`,
`status.rs`, `external.rs`) without them.

