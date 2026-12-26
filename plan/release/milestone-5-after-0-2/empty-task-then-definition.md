# Text after an empty task and a definition has its own places

As a reader of a list of tasks
I want text drawn and mapped back as it is written
so that a search and a selection hit what I see.

## Refinement

* **Found 2026-12-26** by the opus review of the merges from inline-places-parser to
  cells-without-leading-pipe. `"- [ ]\n\n  [z]: /z\n *i* w"` gives a text `" "`, an emphasis with
  an empty source, and `" w"` with the source `w`; a space too many is drawn. Very rare.
* `drop_indent` in `crates/pathlamp-markdown/src/inlines.rs` takes the first paragraph of a task
  to be the one that held the marker. When the marker is alone on its line it is not.
* **2026-12-26:** comrak-1 mended the example (`*i*` at 18..21, `" w"` at 21..23). What is left is
  the tests: one exact, and the generators.

## Acceptance criteria

- [ ] The example gives the emphasis from `*i*` and then `" w"`, and no space before.
- [ ] The range properties have a task marker alone on its line, also with a definition after it.

## Execution notes

* **Crates:** pathlamp-markdown. Tests only. After comrak-1.
* **Points:** 1. **Model:** sonnet, one agent.
