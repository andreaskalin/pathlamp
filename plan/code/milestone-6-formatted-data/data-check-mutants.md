# The data checks are tested where mutants survive

As a developer
I want `pathlamp-data`'s JSON and XML checks and tokenizers tested at
the cases mutation testing found untested
so that a broken check cannot pass the suite.

## Refinement

* **Found by code 6's milestone-end mutants run** (2026-12-15/16,
  `cargo mutants --in-diff` over code 6's lines, `pathlamp-data`
  tested with its own tests and the binary's; run continuing): 57
  missed mutants after 93 of 176. Timeouts (an index `+=` made `*=`
  loops forever) count as caught.
* **Where they survive:**
  * `json.rs` `string` and `hex4`: `\u` escapes (the four hex digits'
    values: `a`–`f`, `A`–`F`), surrogate pairs (a high surrogate must
    be followed by `\u` and a low one in `dc00..=dfff`; a lone low one,
    a high one at the end, a high one followed by a non-escape),
    escapes at the end of the text.
  * `json.rs` `validate`: a `}` right after `{` versus after a comma
    (`{"a":1,}` invalid); `skip_white_space`: `\r` as white space
    (`{\r\n"a":1}` valid, CRLF files); `number`: a number with digits
    after the exponent sign; `tokens`/`Tokens::next`: the last token at
    the very end of the text, a string token that ends the text,
    token boundaries for `true`/`false`/`null`.
  * `outline.rs` `keys`/`string_end`, `plan.rs` `line_ranges`
    (CRLF and the last line without a line feed), `shown.rs` `shown`,
    `kind.rs` `is_json_lines`.
  * `xml.rs`: `find` (the position, not just found), `Doctype::step`
    (an internal subset `[...]` with `>` inside quotes), `validate`
    (the text after the root), `start_tag` (attribute positions), `scan`
    (a `<` inside text and at the end).
  The full list with lines is in the run's `missed.txt`; the survivors
  of the rest of the run (layout, config, core, tui) are added here
  when it ends.
* **Rule:** each test asserts behaviour a reader would notice (valid
  or not, where the check stopped, which rows), not internals. A test
  that fails on today's code is a bug: stop, report it, it becomes its
  own bug story.

## Acceptance criteria

- [x] Every missed mutant listed above is killed by a test, or is
      shown equivalent (no input can tell it apart) with the reason in
      this file; the orchestrator reruns `cargo mutants` on
      `pathlamp-data` with `--iterate` to check.

## Execution notes

* **Crates:** pathlamp-data (tests). No behaviour: one agent.
* **Points:** 3. **Model:** sonnet.

## As built (2026-12-16)

Tests only (`crates/pathlamp-data/tests/{json,xml,outline,shown,kind}.rs`);
no bug found. Each missed mutant was applied by hand and the crate's
tests run: all killed (some as timeouts) except these, equivalent:

* `json.rs` `tokens` `end > 0` → `>= 0`: with `end == 0` the slice is
  empty either way.
* `json.rs` `Tokens::next` `self.i < b.len()` (guard → true, `<` →
  `<=`): the token is cut at the range's end either way; only a range
  ending on a backslash at the text's end differs, which valid JSON
  cannot.
* `json.rs` `Tokens::next`, the loop that steps over a character
  boundary (both `+=`): unreachable for valid JSON (an index lands
  inside a character only after a backslash and a multi-byte
  character, which is invalid). A candidate for removal.
* `outline.rs` `keys` `i += 1` → `*= 1`: the loop after it consumes the
  first character anyway.
* `plan.rs` `line_ranges` `>` → `>=`: an equal length assigns the same
  value.
* `xml.rs` `name_end` `i + 1` → `i * 1`: every name-start byte is a name
  byte.
* `xml.rs` a kept element with `start == open.start` is never in the
  list (`>` → `>=`); `scan`'s `start_tag` `&&` → `||`: kept elements
  start only at start tags, where all three hold.

Merged after `ci --affected`; ticked after the orchestrator's
`cargo mutants --iterate` on `pathlamp-data`.

## The XML survivors of the rerun (2026-12-16)

The rerun on a293fa45 left 22: the 11 equivalents above and 11 new in
`xml.rs` (`scan`, `Out::piece`, `elements`), killed by tests on
branch data-check-mutants-xml except `elements`' `unwrap_or(i + 1)`
fallback (unreachable: `start_tag` succeeded just before, so a name
exists). Waits for a last `--iterate` on `pathlamp-data` to tick.

## Verified (2026-12-17)

`cargo mutants --iterate` on `pathlamp-data` at main 39b09d51
(the run of 2026-12-17): 22 tested, 9 caught, 1 timeout
(`xml.rs` 617, `elements` `+` → `-`, loops: caught), 12 missed, all
the equivalents above (the 11 of the first part and `elements`'
`unwrap_or(i + 1)`). Ticked.
