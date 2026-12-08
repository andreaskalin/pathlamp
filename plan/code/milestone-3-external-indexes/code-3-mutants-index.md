# code 3's surviving mutants: the index crate

As a maintainer
I want a test for each mutant that survived code 3's milestone-end run
in `codeless-index`
so that the tags reader, codegraph's parsers and the call extents are
pinned, not only exercised.

## Refinement

* The run of 2026-12-08 on `main` d7cb883b (`notes.md`, "Mutants,
  2026-12-08") found 311 mutants in the milestone's lines of
  `codeless-index`: 105 caught, 123 missed, 30 unviable, 53 timeouts.
  The missed are listed at the end of this file.
* What they say, read before writing tests:
  * `codegraph.rs` `utc` (the `lastIndexed` parser of staleness, about
    70 of them): no test asserts a parsed value. Pin known times
    (the epoch, a leap day, the last second of a year, a month's last
    day), every rejected form (a month 13, day 31 of a 30-day month,
    29 February of a year that is not leap, 1969, a missing `Z`, a
    non-digit, a short field, a fraction of no digits), and a
    property against a reference: days from a civil date computed
    another way.
  * `codegraph.rs` `is_identifier`, the `kind_of` arms, `parse_query`'s
    arithmetic; `calls.rs` `holds` and `enclosing` (an extent's edges);
    `provider.rs`'s default `later` and `later_counted`.
  * `tags.rs`: `Lines::next`, `Pattern::contained_in`, `Entry::parse`'s
    guards, `parse_address`, `kind_named` and `kind_letter` arms,
    `TagsFile::open`'s header and sorted handling, `sorted`,
    `searchable`, `program`, `find`, `read_under`. The Interrupted
    retry (line 102) needs fault injection: accept it with a reason if
    a test would need a fake reader the crate does not have.
    `first_at_or_after`'s bisection arithmetic may change only speed:
    show it with a test or accept it with the reason.
  * The 53 timeouts: those in loops (`calls.rs:42`, `Lines::next`,
    `first_at_or_after`, `utc`) hang, so they are detected. Re-run the
    others (match-arm deletions, `TagsFile::prefix -> vec![]`) alone
    with a longer timeout; any that survives gets a test.
* Tests only; if a test shows a real bug, fix it in the same story with
  a `red:` commit, and say so in "As built". Re-run `cargo mutants` on
  the touched functions to show them caught (`-j 2`,
  `CARGO_PROFILE_DEV_DEBUG=0`, `--package codeless-index
  --test-package codeless`, under `flock
  /tmp/claude-1000/codeless-mutants.lock`).
* **Split roles:** none. **Points:** 5. **Model:** sonnet.

## Acceptance criteria

- [x] A test for each missed mutant below, or a reason in "As built"
      that it is equivalent or not worth its run time; `cargo mutants`
      scoped to the touched functions finds none missed.
- [x] The timeouts that are not loops re-run alone: caught, or a test.
- [x] Property test: `utc` against an independent civil-date
      computation for any valid `YYYY-MM-DDTHH:MM:SS[.f]Z` from 1970 to
      9999.

## Execution notes

* **Files:** tests in `crates/codeless-index/tests/` (`codegraph.rs`,
  `tags.rs`, `calls.rs`, `provider.rs`); source only for a real bug.
* **Depends on:** nothing. Runs beside code-3-mutants-core (other
  crates).

## The missed mutants

* `crates/codeless-index/src/calls.rs:26:71: replace < with <= in holds`
* `crates/codeless-index/src/calls.rs:37:17: replace && with || in enclosing`
* `crates/codeless-index/src/calls.rs:36:17: replace && with || in enclosing`
* `crates/codeless-index/src/calls.rs:35:25: replace == with != in enclosing`
* `crates/codeless-index/src/codegraph.rs:18:5: replace is_identifier -> bool with true`
* `crates/codeless-index/src/codegraph.rs:18:77: replace == with != in is_identifier`
* `crates/codeless-index/src/codegraph.rs:46:9: delete match arm "struct" | "enum" | "class" in kind_of`
* `crates/codeless-index/src/codegraph.rs:47:9: delete match arm "trait" | "interface" in kind_of`
* `crates/codeless-index/src/codegraph.rs:50:9: delete match arm "enum_member" | "constant" in kind_of`
* `crates/codeless-index/src/codegraph.rs:51:9: delete match arm "module" | "namespace" in kind_of`
* `crates/codeless-index/src/codegraph.rs:95:46: replace + with - in parse_query`
* `crates/codeless-index/src/codegraph.rs:129:5: replace utc -> Option<SystemTime> with None`
* `crates/codeless-index/src/codegraph.rs:136:30: replace && with || in utc`
* `crates/codeless-index/src/codegraph.rs:151:69: replace || with && in utc`
* `crates/codeless-index/src/codegraph.rs:151:56: replace || with && in utc`
* `crates/codeless-index/src/codegraph.rs:151:79: replace > with == in utc`
* `crates/codeless-index/src/codegraph.rs:151:79: replace > with < in utc`
* `crates/codeless-index/src/codegraph.rs:151:79: replace > with >= in utc`
* `crates/codeless-index/src/codegraph.rs:151:94: replace > with >= in utc`
* `crates/codeless-index/src/codegraph.rs:154:30: replace && with || in utc`
* `crates/codeless-index/src/codegraph.rs:154:25: replace == with != in utc`
* `crates/codeless-index/src/codegraph.rs:154:21: replace % with / in utc`
* `crates/codeless-index/src/codegraph.rs:154:21: replace % with + in utc`
* `crates/codeless-index/src/codegraph.rs:154:50: replace || with && in utc`
* `crates/codeless-index/src/codegraph.rs:154:45: replace != with == in utc`
* `crates/codeless-index/src/codegraph.rs:154:39: replace % with / in utc`
* `crates/codeless-index/src/codegraph.rs:154:39: replace % with + in utc`
* `crates/codeless-index/src/codegraph.rs:154:64: replace == with != in utc`
* `crates/codeless-index/src/codegraph.rs:154:58: replace % with + in utc`
* `crates/codeless-index/src/codegraph.rs:156:9: delete match arm 1 | 3 | 5 | 7 | 8 | 10 | 12 in utc`
* `crates/codeless-index/src/codegraph.rs:157:9: delete match arm 4 | 6 | 9 | 11 in utc`
* `crates/codeless-index/src/codegraph.rs:159:9: delete match arm 2 in utc`
* `crates/codeless-index/src/codegraph.rs:158:14: replace match guard leap with true in utc`
* `crates/codeless-index/src/codegraph.rs:158:14: replace match guard leap with false in utc`
* `crates/codeless-index/src/codegraph.rs:162:38: replace || with && in utc`
* `crates/codeless-index/src/codegraph.rs:162:8: delete ! in utc`
* `crates/codeless-index/src/codegraph.rs:162:46: replace < with == in utc`
* `crates/codeless-index/src/codegraph.rs:167:56: replace + with - in utc`
* `crates/codeless-index/src/codegraph.rs:167:56: replace + with * in utc`
* `crates/codeless-index/src/codegraph.rs:167:46: replace - with + in utc`
* `crates/codeless-index/src/codegraph.rs:167:46: replace - with / in utc`
* `crates/codeless-index/src/codegraph.rs:167:38: replace + with - in utc`
* `crates/codeless-index/src/codegraph.rs:167:38: replace + with * in utc`
* `crates/codeless-index/src/codegraph.rs:167:34: replace * with + in utc`
* `crates/codeless-index/src/codegraph.rs:167:34: replace * with / in utc`
* `crates/codeless-index/src/codegraph.rs:167:42: replace / with % in utc`
* `crates/codeless-index/src/codegraph.rs:167:42: replace / with * in utc`
* `crates/codeless-index/src/codegraph.rs:167:60: replace / with * in utc`
* `crates/codeless-index/src/codegraph.rs:168:64: replace - with + in utc`
* `crates/codeless-index/src/codegraph.rs:168:64: replace - with / in utc`
* `crates/codeless-index/src/codegraph.rs:168:58: replace + with - in utc`
* `crates/codeless-index/src/codegraph.rs:168:58: replace + with * in utc`
* `crates/codeless-index/src/codegraph.rs:168:40: replace - with + in utc`
* `crates/codeless-index/src/codegraph.rs:168:40: replace - with / in utc`
* `crates/codeless-index/src/codegraph.rs:168:35: replace - with + in utc`
* `crates/codeless-index/src/codegraph.rs:170:14: replace += with *= in utc`
* `crates/codeless-index/src/codegraph.rs:171:13: delete match arm 1 | 3 | 5 | 7 | 8 | 10 in utc`
* `crates/codeless-index/src/codegraph.rs:172:13: delete match arm 4 | 6 | 9 | 11 in utc`
* `crates/codeless-index/src/codegraph.rs:173:18: replace match guard leap with true in utc`
* `crates/codeless-index/src/codegraph.rs:173:18: replace match guard leap with false in utc`
* `crates/codeless-index/src/codegraph.rs:179:25: replace match guard !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) with true in utc`
* `crates/codeless-index/src/codegraph.rs:179:25: replace match guard !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) with false in utc`
* `crates/codeless-index/src/codegraph.rs:179:44: replace && with || in utc`
* `crates/codeless-index/src/codegraph.rs:179:25: delete ! in utc`
* `crates/codeless-index/src/codegraph.rs:186:61: replace + with - in utc`
* `crates/codeless-index/src/codegraph.rs:186:61: replace + with * in utc`
* `crates/codeless-index/src/codegraph.rs:186:47: replace + with - in utc`
* `crates/codeless-index/src/codegraph.rs:186:47: replace + with * in utc`
* `crates/codeless-index/src/codegraph.rs:186:33: replace + with - in utc`
* `crates/codeless-index/src/codegraph.rs:186:33: replace + with * in utc`
* `crates/codeless-index/src/codegraph.rs:186:24: replace * with + in utc`
* `crates/codeless-index/src/codegraph.rs:186:24: replace * with / in utc`
* `crates/codeless-index/src/codegraph.rs:186:40: replace * with + in utc`
* `crates/codeless-index/src/codegraph.rs:186:40: replace * with / in utc`
* `crates/codeless-index/src/codegraph.rs:186:56: replace * with + in utc`
* `crates/codeless-index/src/codegraph.rs:187:21: replace + with - in utc`
* `crates/codeless-index/src/provider.rs:87:9: replace Provider::later -> Result<Vec<Hint>, String> with Ok(vec![])`
* `crates/codeless-index/src/provider.rs:95:9: replace Provider::later_counted -> Result<(Vec<Hint>, usize), String> with Ok((vec![], 0))`
* `crates/codeless-index/src/provider.rs:95:9: replace Provider::later_counted -> Result<(Vec<Hint>, usize), String> with Ok((vec![], 1))`
* `crates/codeless-index/src/tags.rs:102:31: replace match guard e.kind() == io::ErrorKind::Interrupted with true in Lines::next`
* `crates/codeless-index/src/tags.rs:116:43: replace > with == in Lines::next`
* `crates/codeless-index/src/tags.rs:116:43: replace > with >= in Lines::next`
* `crates/codeless-index/src/tags.rs:116:30: replace + with * in Lines::next`
* `crates/codeless-index/src/tags.rs:215:9: replace Pattern::contained_in -> bool with false`
* `crates/codeless-index/src/tags.rs:269:56: delete ! in Entry::parse`
* `crates/codeless-index/src/tags.rs:274:25: replace match guard field.chars().count() == 1 with true in Entry::parse`
* `crates/codeless-index/src/tags.rs:274:25: replace match guard field.chars().count() == 1 with false in Entry::parse`
* `crates/codeless-index/src/tags.rs:272:82: replace > with == in Entry::parse`
* `crates/codeless-index/src/tags.rs:274:47: replace == with != in Entry::parse`
* `crates/codeless-index/src/tags.rs:298:30: replace != with == in parse_address`
* `crates/codeless-index/src/tags.rs:309:62: replace + with * in parse_address`
* `crates/codeless-index/src/tags.rs:318:9: delete match arm "function" | "func" | "procedure" | "subroutine" in kind_named`
* `crates/codeless-index/src/tags.rs:319:9: delete match arm "method" in kind_named`
* `crates/codeless-index/src/tags.rs:320:9: delete match arm "class" | "struct" | "union" | "enum" | "object" in kind_named`
* `crates/codeless-index/src/tags.rs:323:9: delete match arm "macro" | "define" in kind_named`
* `crates/codeless-index/src/tags.rs:324:9: delete match arm "constant" | "const" | "enumerator" in kind_named`
* `crates/codeless-index/src/tags.rs:325:9: delete match arm "module" | "namespace" | "package" in kind_named`
* `crates/codeless-index/src/tags.rs:333:9: delete match arm "f" in kind_letter`
* `crates/codeless-index/src/tags.rs:336:9: delete match arm "i" in kind_letter`
* `crates/codeless-index/src/tags.rs:337:9: delete match arm "t" in kind_letter`
* `crates/codeless-index/src/tags.rs:338:9: delete match arm "d" in kind_letter`
* `crates/codeless-index/src/tags.rs:339:9: delete match arm "e" | "C" in kind_letter`
* `crates/codeless-index/src/tags.rs:340:9: delete match arm "n" | "p" | "M" in kind_letter`
* `crates/codeless-index/src/tags.rs:349:39: replace << with >>`
* `crates/codeless-index/src/tags.rs:368:37: replace match guard line.starts_with(HEADER) with false in TagsFile::open`
* `crates/codeless-index/src/tags.rs:373:25: delete match arm (Some("!_TAG_FILE_SORTED"), Some(value)) in TagsFile::open`
* `crates/codeless-index/src/tags.rs:399:9: replace TagsFile::sorted -> bool with true`
* `crates/codeless-index/src/tags.rs:399:9: replace TagsFile::sorted -> bool with false`
* `crates/codeless-index/src/tags.rs:407:9: replace TagsFile::searchable -> bool with true`
* `crates/codeless-index/src/tags.rs:407:21: replace || with && in TagsFile::searchable`
* `crates/codeless-index/src/tags.rs:407:40: replace <= with > in TagsFile::searchable`
* `crates/codeless-index/src/tags.rs:412:9: replace TagsFile::program -> Option<&str> with None`
* `crates/codeless-index/src/tags.rs:412:9: replace TagsFile::program -> Option<&str> with Some("")`
* `crates/codeless-index/src/tags.rs:447:33: replace < with <= in TagsFile::find`
* `crates/codeless-index/src/tags.rs:463:21: replace && with || in TagsFile::find`
* `crates/codeless-index/src/tags.rs:462:21: replace && with || in TagsFile::find`
* `crates/codeless-index/src/tags.rs:493:27: replace + with - in TagsFile::first_at_or_after`
* `crates/codeless-index/src/tags.rs:493:27: replace + with * in TagsFile::first_at_or_after`
* `crates/codeless-index/src/tags.rs:493:42: replace / with % in TagsFile::first_at_or_after`
* `crates/codeless-index/src/tags.rs:493:35: replace - with / in TagsFile::first_at_or_after`
* `crates/codeless-index/src/tags.rs:579:28: replace || with && in read_under`
* `crates/codeless-index/src/tags.rs:579:46: replace > with == in read_under`
* `crates/codeless-index/src/tags.rs:579:46: replace > with >= in read_under`

## As built (2026-12-08)

* The milestone-end run had named `--test-package codeless` only, so
  the crate's own tests never ran against its mutants; most of the 123
  were caught by tests that existed. This story's runs used
  `--test-package codeless-index` (`notes.md`, the correction under
  "Mutants, 2026-12-08").
* **A real bug, found and fixed** (red commit cc1d465e, fix cd57441a):
  a sorted `tags` file with a line longer than one block hid the
  entries before it from a lookup, because the bisection counted the
  long line as sorting before the target. `Lines::next` now keeps a
  long line's start up to its first tab, and the bisection compares
  that.
* New tests in `crates/codeless-index/tests/`: `status_time.rs` (`utc`:
  known times, leap days, every refused form; the property
  `any_valid_time_from_1970_to_9999_is_read_as_walked_days_plus_the_clock`
  against a reference that walks the calendar month by month),
  `tags_reading.rs`, `tags_long_lines.rs`, and additions to `calls.rs`,
  `codegraph.rs`, `provider.rs`. A scoped run of 267 mutants over the
  touched functions: 228 caught, 17 unviable, 12 timeouts (all
  infinite loops, so detected), 10 missed, of which one got a test and
  nine are accepted:
  * `Lines::next` line 104, the retry on `Interrupted` (three
    mutants): a test needs `File::read` to return EINTR, which a
    regular file does not, and `Lines` has no seam for a fake reader.
  * `first_at_or_after` line 496 (five mutants of the midpoint
    arithmetic): each still finds the right entry and only makes the
    bisection a near-linear walk; showing that needs a timing
    assertion, flaky under load.
  * `provider.rs:87` (`later -> Ok(vec![])`): the default body is
    already that.
* Verified by the orchestrator: ci, clippy (both feature sets), red 1
  of 1.
