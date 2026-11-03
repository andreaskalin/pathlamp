# The tree-sitter test that crashes

As a reader (or a maintainer, for a test)
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **Found 2026-11-03** by the orchestrator, verifying
  hook-on-every-open: `cargo xtask ci` failed with the test binary
  `codeless-index --test tree_sitter`
  (`crates/codeless-index/tests/tree_sitter.rs`) killed by SIGSEGV;
  the kernel log names the thread `any_text_in_any` (the property test
  `any_text_in_any_covered_language_gives_ranges_inside_it`, random
  text into every covered language's grammar) on CPU 6.
* **Not the faulty core.** Every run was pinned with `taskset -c
  0-7,10-31`, and a second crash, reproduced the same day, was on
  CPU 5. So it is taken as a software bug.
* **What reproduces it.** That property test alone, 30 runs (7680
  cases), did not crash. The whole binary (its tests run in parallel
  threads) crashed once in 64 runs, about 7 minutes of looping. So
  the likely causes, none shown yet: something in a grammar's
  generated C or external scanner that is not safe across threads
  (`codeless-index/src/tree_sitter/mod.rs` keeps the
  `TagsConfiguration`s in `OnceLock`s shared by all callers; is a
  configuration, or a query cursor, used by two threads at once, and
  does the `tree-sitter-tags` crate allow that?); deep recursion on
  some input overflowing a test thread's 2 MB stack inside C, where
  Rust's guard-page handler does not report it; or an input-specific
  fault that only the parallel run happens to reach. Find out which.
* **Why it matters beyond the test.** In the viewer the outline is
  built off the main loop, and a file's content must never be able to
  crash codeless. If the cause is in a grammar and cannot be fixed
  here, the fix is to keep the viewer alive (for example, the
  smallest change that stops the sharing or the depth) and to report
  the grammar's bug upstream in words in "As built" (do not file it;
  the orchestrator asks Andreas).
* No debugger is installed (`rust-gdb` is, `gdb` is not) and nothing
  may be installed with `sudo`. Apport collects core dumps. Narrow it
  down by running parts: one language at a time, `--test-threads=1`
  against the default, the property test beside one other test.
  Keep each loop bounded (minutes, not hours), in the daytime.
* Test first: a `red:` commit that shows the bug (a test or a loop
  that crashes reliably, or its rate before and after), then the fix.
  If no reliable reproduction is found within the story's points,
  stop and report what was learned.
* **Split roles:** none. **Points:** 3. **Model:** opus.

## Acceptance criteria

- [ ] The cause is named in "As built", with the evidence for it.
- [ ] The crash is shown by a test or a bounded loop that failed
      before the fix and passes after it; the whole `tree_sitter`
      test binary passes 200 runs in a row (pinned with `taskset -c
      0-7,10-31`).
- [ ] If a grammar is at fault, the viewer no longer reaches the
      fault, and the grammar's bug is described in "As built" for an
      upstream report.

## Execution notes

* **Crates:** codeless-index (`src/tree_sitter/`, `tests/tree_sitter.rs`).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** opus.
