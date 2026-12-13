# XML formatted, with every line mapped to the file



## Refinement

As a reader of XML written on one line
I want it indented, one element per line
so that I can read its structure.

## Acceptance criteria

* As format-json-layout, for XML: elements indented, text content kept
  as it is (mixed content and `xml:space="preserve"` are never
  reflowed), comments, CDATA and processing instructions shown as
  written.
* Parser: a pure-Rust tokenizer (no C). A new dependency is recorded in
  THIRD-PARTY.md with its licence and passes `cargo deny`; writing our
  own small tokenizer is the alternative, decided at adjustment.

## Execution notes

* **Depends on:** - [ ] One-line XML lays out indented; every line's source range is the
      part of the file it shows (property test, red first).
- [ ] Text content, mixed content and CDATA are shown unchanged;
      invalid XML shows the original with a message.
* **Points:** 5.
* **Split roles:** yes (layout's source mapping).
* **Model:** opus.
