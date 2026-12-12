# Turning implicit links on finds the links of the document shown

As a reader who turns implicit links on while reading
I want the document I am looking at to get its links then
so that the setting acts at once, not only on the next document.

## Refinement

* **Found 2026-12-12** by the test writer of
  [implicit-links-relayout-cost](implicit-links-relayout-cost.md):
  after `config.set nav.implicit_links true`, the viewer never asks for
  the links of the document already shown. It asked once when it
  showed the document (`crates/codeless-tui/src/implicit.rs`,
  `refresh`, once per document and revision), and with the option off
  that started no job; nothing asks again when the option changes.
  That story's test sends `doc.links` itself to start the job.
* **Expected:** turning the option on asks for the shown document's
  links (the detection job starts, the links appear as on opening);
  turning it off shows the document without them at once.
* **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] With the option off, a markdown document naming an existing
      file shows no implicit link; `config.set nav.implicit_links
      true` starts the detection job, and once it is collected the link
      is shown, with no `doc.links` sent by the test.
- [x] Turning it off again shows the document without implicit links
      on the next turn.

## Execution notes

* **Files:** `crates/codeless-tui/src/implicit.rs`; tests beside the
  implicit-links tests in `crates/codeless-tui/tests/`.
* **Depends on:** implicit-links-relayout-cost.

## As built

* `crates/codeless-tui/src/implicit.rs`: `refresh` reads
  `nav.implicit_links` through `config.get` and keeps the value it saw.
  When it differs from the last one, the client forgets what it asked
  (so `doc.links` is asked again, which starts the detection job when
  the option is on), drops a pending relayout and lays the document out
  again with `reweave`, which shows it without implicit links when the
  option is off. No contract changed.
* Tests: `crates/codeless-tui/tests/implicit_links_option.rs` (option
  off shows no link; on finds the links with no `doc.links` sent, the
  loop turned by `job.list` until `doc.finished`; off again shows no
  links on the next turn).
