# A reload keeps the place in a document formatted by a job

As a reader of a large formatted JSON file
I want a reload to keep my place there too
so that large files behave as small ones.

## Refinement

* **Found 2026-12-19** by reload-keeps-screen. JSON and XML over 256 KiB
  (`INLINE_BYTES`, `crates/pathlamp-core/src/format.rs`) are formatted by
  a job. After a reload the view shows the text as written until the
  job ends, and `set_document_format` (`crates/pathlamp-tui/src/view.rs`)
  then goes back to the place in the text as written, not to the one the
  reader had before the reload.
* Measured with 4000 records, the top at layout line 2700, after a
  `doc.reload` of the unchanged file:
  * many source lines: the top is 2698 (the same before
    reload-keeps-screen);
  * one source line, with `format.max_line` raised above its default of
    64 KiB: the top is 6923, another record altogether (0 before
    reload-keeps-screen).
* **Fix:** the place held before the reload (`Held`) is kept until the
  plan is there, and dropped when the reader moves meanwhile.

## Acceptance criteria

- [ ] Both cases above: after the job ends, cursor, top and screen are
      as before the reload.
- [ ] A motion while the job runs wins over the held place.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet.
