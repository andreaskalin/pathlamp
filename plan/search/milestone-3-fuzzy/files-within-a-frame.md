# Finding files stays within a frame

As a reader
I want the file finder to answer without freezing the viewer
so that typing in it stays smooth in a large project.

## Refinement

Split from file-finder on 2026-10-25. Its agent measured, in
release, `search.files` answering from a cached list of 100 000
paths of about 50 characters: 75 ms (`x`, no match), 260 ms (`arch`,
no match), 450 ms (`cmdfile`, every path matches); about a tenth of
that at 10 000 paths. The answer is scored with `fuzzy_match` on the
main loop, so this breaks the hard rule "no command blocks the main
loop for longer than a frame" (`CLAUDE.md`). Nothing binds a key to
`search.files` yet (tui 7's file-finder-ui will).

* **Make the matcher cheaper**, in `crates/codeless-search/src/fuzzy.rs`
  (pure): a subsequence check before the scoring (most candidates do
  not match and leave at once), the score tables allocated once per
  call and reused across candidates instead of per candidate, and no
  `Vec<char>` of the candidate when it is ASCII. The ranking, the
  positions and every existing test stay as they are.
* **Score off the loop when the list is large.** Measure the cheaper
  matcher first. If scoring the capped list can still exceed a frame
  (16 ms) in a debug build on the slowest case, scoring a list above
  a threshold (a constant, chosen from the measurement) runs as a
  job, as the walk does: the answer is then the job's handle, with
  `job` and `state`, and `--wait` gives the final matches.
* **Contract.** The `search.files` row of
  `docs/command-signatures.md` says the answer carries `job` and
  `state` "while the walk runs". If scoring becomes a job, it reads
  "while the walk or the scoring runs". That is a contract change,
  for Andreas (the question is in the handoff); the orchestrator
  edits the row. If the cheaper matcher alone is fast enough, the row
  is unchanged and this point falls away.

## Acceptance criteria

- [x] A bench test (in `cargo xtask bench`, release) scores 100 000
      generated paths of about 50 characters for three patterns (no
      match, a few matches, every path matches) and prints each time;
      the figures are recorded in "As built".
- [x] The cheaper matcher gives the same results as before: every
      existing test of `fuzzy.rs` and `text.fuzzy` passes unchanged,
      and a property test compares it with the plain dynamic
      programme on random queries and candidates.
- [x] No `search.files` call keeps the main loop longer than 16 ms in
      a debug build with 100 000 cached paths: a test with a loop
      measures the dispatch for the three patterns. If that needs the
      scoring job, the answer above the threshold carries `job` and
      `state`, and `codeless ctl search.files … --wait` prints the
      final, complete matches.
- [x] file-finder's tests pass unchanged.

## Execution notes

* **Crates:** codeless-search (`fuzzy.rs`), codeless-core
  (`commands/search_files.rs`), xtask (the bench).
* **Commands:** none new; maybe one word of the `search.files` row.
* **Depends on:** file-finder (merged).
* **Split roles:** none.
* **Model:** opus (performance, a job, a measured threshold).
* **Points:** 3.

## As built

* **Matcher** (`crates/codeless-search/src/fuzzy.rs`): a private
  `Matcher` holds the query and its tables across candidates; both
  `fuzzy_score` and `fuzzy_match` go through it. An ASCII candidate
  whose bytes do not hold an ASCII query in order leaves before its
  characters are collected. The candidate's characters go into a
  buffer kept across candidates (one `Vec<char>` per call, not per
  candidate). A forward and a backward greedy placement give, for each
  query character, the band of positions where it can sit in a whole
  alignment; the dynamic programme fills and reads only those cells,
  which cannot change a value or a tie the full table gives. The
  plain programme stays in the test module as the oracle; two
  property tests compare score and positions (with Kelvin sign, `İ`,
  `å` and separators in the alphabet) and the whole ranking.
* **Bench**: `crates/codeless-search/tests/fuzzy_budget.rs` (100 000
  generated paths of 51 characters, patterns `qz` none, `kwy` 100,
  `cratesrc` all; fastest of three runs) runs in `cargo xtask bench`
  on a release build with `CODELESS_BENCH_FUZZY_MS=100`;
  `crates/codeless-core/tests/files_budget.rs` (a project of 100 000
  files, a session with a loop) times each dispatch on the debug
  build and fails above 16 ms. Both also run in `ci`, the first
  without a bound.
* **Figures** (2026-10-25, this machine, `fuzzy_match` over 100 000
  paths):

  | pattern | before, release | after, release | after, debug |
  |---|---|---|---|
  | `qz` (none) | 81 ms | 3 ms | 28 ms |
  | `kwy` (100) | 113 ms | 3 ms | 28 ms |
  | `cratesrc` (all) | 296 ms | 43 ms | 456 ms |

  Before, in debug: 645, 901 and 2 331 ms (44-character paths).
* **The scoring job was needed**: the cheaper matcher still takes
  456 ms in debug (43 ms in release) when every path matches. A list
  of more than `SCORED_AT_ONCE` = 2 000 paths is scored by a job
  `search.files` (measured at 2 000 paths, every one matching, in
  debug: 9.4–9.8 ms in the loop; none matching: 0.6 ms). In
  `crates/codeless-core/src/commands/search_files.rs` the list is
  kept in the batches it was listed in (`Arc<[String]>` each), so the
  job takes a clone of the list without copying a path. Above the
  threshold the answer has no `matches` and is that job's handle
  (`job`, `state`); the job's result is the answer from the list as
  it was at the call (`complete: false` if the walk was still
  running). A call cancels the scoring of an earlier call still
  running (typing in the finder spawns one per key). With no loop
  (`codeless run`) the list is scored at once, as before. Dispatch
  at 100 000 paths, debug: 0.1 ms for each of the three patterns.
* **Contract, open**: the `search.files` row of
  `docs/command-signatures.md` still says `job` and `state` come
  "while the walk runs"; it needs "while the walk or the scoring
  runs". Not edited here (for Andreas). The command's own description
  in the code says so already.
* Tests: `files_budget.rs` (the three dispatches, waiting gives the
  complete matches, a later call cancels an earlier scoring), and
  `crates/codeless/tests/search_files.rs`
  `a_list_above_the_scoring_threshold_answers_with_a_job_and_wait_prints_the_complete_matches`
  (2 503 files: `ctl` without `--wait` gives the handle, with
  `--wait` the complete matches). file-finder's tests are unchanged.
