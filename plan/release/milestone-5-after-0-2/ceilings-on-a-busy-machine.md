# Tests with a time limit measure more than once

As the maintainer
I want a test with a limit in seconds to fail only when the code is slow
so that a full run beside other work means something.

## Refinement

* **Found 2026-12-26**, after ansi-ratio-on-runners, which mended the ratios and left these: in a full `ci` at
  a load of 107 on 30 CPUs three of some 1,060 programs failed, all with one measurement against a fixed limit:
  `re_anchoring_in_16_mib_of_blank_lines_stays_within_the_budget` (`crates/pathlamp-nav/tests/reanchor_repeated_line_budget.rs`,
  4.5 s, limit 4), `a_document_of_one_5_mb_line_has_no_unit_per_grapheme`
  (`crates/pathlamp-layout/tests/map_compact.rs`, which does not run alone) and
  `a_key_typed_into_the_search_prompt_of_a_large_document_stays_within_the_budget`
  (`crates/pathlamp-tui/tests/search_keystroke_budget.rs`).
* The others of the kind, by that story's list: `files_budget` (16 ms), `search_budget`,
  `implicit_links_budget`, `linked_document_budget`, `paste_search_budget`, `reload_history_budget`,
  `goto_bottom`, `reload_long_last_line`, `records_reordered`.
* Settled: the helpers of `test-support/` (fastest of several rounds, CPU time where the work is on one
  thread). No limit is loosened. No product code.

## Acceptance criteria

- [ ] Every test above measures more than once before it fails, or its time on the CPU.
- [ ] Code made slow on purpose still fails each kind.

## Execution notes

* **Crates:** tests of several. **Split roles:** none.
* **Points:** 1. **Model:** sonnet.
