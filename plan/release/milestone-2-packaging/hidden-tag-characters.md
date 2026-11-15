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
* **⚠️ Decision for Andreas (sanitising behaviour).** Recommended
  default: a tag character becomes `U+FFFD`, as C1 controls and the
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

- [ ] Every tag character is replaced as decided; sanitising stays
      idempotent and the source mapping (`pieces`) keeps one
      replacement per character (property test).
- [ ] The module's table in `sanitise.rs` lists them, and the hostile
      fixtures gain a file with hidden tag text.

## Execution notes

* **Crates:** codeless-text (`sanitise.rs`), fixtures.
* **Depends on:** Andreas's answer.
