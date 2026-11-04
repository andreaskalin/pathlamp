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

## As built (2026-11-03)

* **Cause: tree-sitter-bash 0.25.1's external scanner, input-specific,
  not threads and not the stack.** In `scan` (`src/scanner.c`, the
  `brace_start:` label, lines 1158 and 1172), looking for a brace
  range like `{1..9}`, it calls C's `isdigit(lexer->lookahead)` on the
  code point after `{` (and after `{1..2`). `isdigit` is defined only
  for a value of `unsigned char` or `EOF`; glibc looks the value up in
  a table of 384 entries (`__ctype_b`), so a code point above U+00FF
  reads up to 2 MB past its end. Whether that address is mapped
  depends on the address-space layout, which changes with each run:
  hence a crash in some runs only.
* **Evidence.** A loop of random strings (the property test's
  `any::<String>()`), 8 threads with each input written to a file
  before it was parsed, crashed within two seconds. Of the eight
  inputs in flight one crashed again alone, in one thread, 9 runs in
  10: a shell input. Deleting characters while it still crashed left
  `{` followed by U+E019A. With the bash grammar alone (a bare
  `tree_sitter::Parser`, no tags): `{` + U+E0100 crashed 5 of 5,
  `{` + U+10FFFF 15 of 20, `{1..2` + U+10FFFF 18 of 20; `{` + U+10000,
  U+1F600, U+00E9, `{a`, and U+E019A without the brace did not. No
  other grammar's scanner calls the narrow `<ctype.h>` functions. The
  property test reaches it only when it draws the shell, a `{` and a
  far code point right after it, about once in 16 000 cases (once in
  64 runs of 256), and running it alone or with others makes no
  difference beyond the number of cases.
* **Fix.** A grammar in the registry is marked `bytes_only`
  (tree-sitter-bash alone), and for it the text the parser is given
  has each code point above U+00FF as as many DEL bytes
  (`within_a_byte` in `src/tree_sitter/mod.rs`); names and ranges are
  still taken from the real text. The grammar reads DEL as it reads
  such a code point: its lexer's word sets hold everything from `~` to
  U+10FFFF, and in the C locale (codeless never calls `setlocale`)
  glibc's `iswalpha`, `iswalnum` and `iswspace` are false for both. A
  range that would fall inside a code point is no symbol, as before.
  One difference: the scanner stores a heredoc's delimiter one byte
  per code point, so two delimiters of as many non-Latin-1 characters
  now compare equal (`cat <<日` is ended by a line `本`). Before the
  fix truncation gave the same kind of collision (U+0165 and U+0265
  both read as `e`); an outline only, never a crash.
  The source's id includes the marking, so outlines cached before are
  rebuilt. Covers the viewer too: every outline goes through
  `TreeSitterSource::symbols`.
* **Tests.** `a_code_point_after_a_brace_is_shell_text_like_any_other`
  (`tests/tree_sitter.rs`): `{c` and `{1..2c` for a code point every
  4096 from U+0100, plus U+E0100 and U+10FFFF, in one script, parsed
  in a child process (the test binary run again for that test alone)
  so that a crash is a failed test, which `cargo xtask red` needs;
  before the fix the parse crashed 50 runs of 50. Beside it
  `shell_names_in_any_script_are_found_as_written`, passing before and
  after: names with `ü`, `日本` and `𝔣` are found as written.
* **Rates.** Before: once in 64 runs of the whole binary (the story);
  the hunting loop crashed in under 20 000 cases per thread. After:
  2.4 million random shell inputs and 2.4 million in any language in
  the same loop, no crash; the whole `tree_sitter` binary 200 runs
  of 200 passed (pinned, four at a time).
* **For upstream (tree-sitter-bash), in words.** "The external
  scanner calls `isdigit()` on `lexer->lookahead`, a Unicode code
  point, at `brace_start` (scanner.c 1158 and 1172 in 0.25.1). For a
  value above 255 this is undefined behaviour; glibc indexes past its
  ctype table and the process dies by SIGSEGV for input as small as
  `{` followed by U+E0100. `iswdigit()`, or `c >= '0' && c <= '9'`,
  fixes it." Already known upstream (found by an anonymous search
  today, not filed by us): issue #361 "Brace-expansion scanner calls
  isdigit() on code points (out-of-bounds read past 255)" and pull
  request #348 "fix(scanner): use iswdigit in brace_start to avoid
  out-of-bounds isdigit", both open; master still has the calls, and
  0.25.1 is the latest release. When a release with the fix is taken,
  the `bytes_only` marking can go.
