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

## Acceptance criteria

- [ ] The example and its siblings map back right, with an exact test.
- [ ] The properties of `crates/pathlamp-layout/tests/props.rs` are run with CRLF as well,
      and 5,000 cases pass.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). After narrow-quoted-code-cell.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
