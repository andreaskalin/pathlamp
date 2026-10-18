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

- [x] Both properties pass at `PROPTEST_CASES=5000` with no rejects
      limit reached.
- [x] Their assertions are unchanged.

## Execution notes

* **Crates:** codeless-layout (tests only).
* **Model:** sonnet.
* **Points:** 2.
* **Split roles:** no (tests only; no layout code changes).

## As built

* `block_modes.rs`: `code` is drawn from two patterns (a first line that
  starts with a letter; or one or two leading newlines followed by a
  line with a letter, then more lines). Together they are the old
  pattern minus the strings the filter threw away.
* `code_frames.rs`: `code` starts with a letter (`[a-z][a-z ]{0,5}...`),
  which is exactly "first line not blank, not starting with a space".
  The `(">", ">")` container is offered only when `fenced` is true,
  through `prop_flat_map`.
* The `prop_assume!` calls are gone; the assertions are unchanged.
