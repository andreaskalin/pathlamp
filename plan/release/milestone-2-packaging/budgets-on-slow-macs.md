# The time limits of the tests hold on GitHub's Intel Macs

As the maintainer
I want a slow machine not to be a red job
so that the tag's CI run, which publishes, can be green.

## Refinement

* **Found 2026-12-24**: GitHub had almost no arm64 Macs, so the suite ran on
  `macos-26-intel` and `macos-15-intel`, debug, with nothing else on them:
  * `paste_search_budget.rs`, 64 KiB into `/`: 1487, 1821, 2234, 2236 and 2568 ms
    (bound 1500); the heading and file finders 99 to 476 ms.
  * `crates/pathlamp-core/src/commands/open.rs`, unit tests
    `a_step_to_or_from_a_far_column_of_a_file_does_not_walk_the_line` (434 ms) and
    `every_mark_in_a_long_line_is_kept_within_it_in_about_one_pass`: failed in one
    run of four, passed in three.
  * `outline_without_colour.rs`: the outline not complete after 3 s, once.
* Same shape as long-line-budgets-on-runners: find what the turn does, then make
  it cheaper or set the bound from measurements, with the reason in the comment.
  Not a bound raised blindly. The paste is on the main loop: a frame is the rule.

## Acceptance criteria

- [ ] What the paste into `/` spends its time on is recorded here, and it is
      cheaper, or the bound says why it is what it is.
- [ ] The two unit tests fail for the fault they are about on a slow machine and
      only then (a ratio to a reference measured in the test, say).
- [ ] The outline's wait is a bound against a hang, not a budget.
- [ ] All of them pass ten times in a row on both Intel machine types.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-core, pathlamp-tui.
* **Points:** 3. **Model:** opus.
