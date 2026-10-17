# Two layout properties that give up at high case counts

As the maintainer
I want the layout's property tests to pass at any case count
so that raising `PROPTEST_CASES` checks more instead of failing.

Moved from the backlog on 2026-10-17 (Andreas: bugs are fixed before
the release). `block_modes.rs` `a_mode_never_loses_text` and
`code_frames.rs` `code_in_containers_shows_every_character_once_and_no_prefix`
abort with "too many global rejects" at `PROPTEST_CASES=2000` and up:
their `prop_assume!` discards about a third of the cases.

## Refinement

* Generate valid cases instead of filtering them; keep what each
  property asserts unchanged.

## Acceptance criteria

- [ ] Both properties pass at `PROPTEST_CASES=5000` with no rejects
      limit reached.
- [ ] Their assertions are unchanged.

## Execution notes

* **Crates:** codeless-layout (tests only).
* **Model:** sonnet.
* **Points:** 2.
* **Split roles:** no (tests only; no layout code changes).
