# A code span over lines that end in CRLF maps back right

As a reader of a file written on Windows
I want the cursor, the selection and the marks on the character I see
so that I copy what I point at.

## Refinement

* **Found 2026-12-24** by the search for siblings of narrow-quoted-code-cell; older, and
  another cause. The parser strips a CRLF at the start of a code span as it does an LF
  (`crates/pathlamp-markdown/src/joined.rs`); `is_stripped` in
  `crates/pathlamp-layout/src/inline.rs` takes it that it does not. What is drawn is
  right, the places are not.
* Of 418,704 small documents with code spans over several lines, 3,086 are wrong with
  CRLF, none with LF. An example, where the last `>` maps to 16 and not to 14:
  `"- > x`\r\n      > `\r\n"`.
* The property that found the LF case never makes a CRLF: its generator should.
* **2026-12-28, before it is built:** `joined.rs` is gone since a4f64f30: places in paragraphs of many lines are comrak's own (1.4). `is_stripped` and its
  sentence about a CRLF are still there. So the counts above are of an older parser: the test writer runs the example and the search with CRLF again
  first, and the story follows what is wrong today. Nothing wrong any more: the properties get CRLF, and the story is done with that (`--allow-none`).
* **Measured 2026-12-28:** of 400,528 small documents (all of up to five parts) LF is wrong in none, CRLF has other places in 255; of 1.3 million random ones in 2,302.
  Always a `>` that a code span shows, when the span begins with a line ending: it maps to a blank before it, or to a hidden marker of an earlier line. The example above is right
  today, its sibling under two quotes is not: `"> > x`\r\n>       > `\r\n"` gives 8 for 16.

## Acceptance criteria

- [x] The example and its siblings map back right, with an exact test.
- [x] The properties of `crates/pathlamp-layout/tests/props.rs` are run with CRLF as well,
      and 5,000 cases pass.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After narrow-quoted-code-cell.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

**Verified 2026-12-28:** all red commits are proven. The parser reads every line ending as an LF, also at the start of a code span; `is_stripped` still said that a CRLF there stays. Of 320,000
small documents 54 had other places with CRLF than with LF before, none has now; with LF nothing changed. The properties ran with 5,000 cases. A tag over several lines had the same fault after a lone CR, mended too. `ci` at ddfd6917: passed, 13,501 tests, four stories together.
Accepted: a file with lone CRs only (an old Mac) is still drawn differently in places, as before.
