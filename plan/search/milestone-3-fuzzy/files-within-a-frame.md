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

- [ ] A bench test (in `cargo xtask bench`, release) scores 100 000
      generated paths of about 50 characters for three patterns (no
      match, a few matches, every path matches) and prints each time;
      the figures are recorded in "As built".
- [ ] The cheaper matcher gives the same results as before: every
      existing test of `fuzzy.rs` and `text.fuzzy` passes unchanged,
      and a property test compares it with the plain dynamic
      programme on random queries and candidates.
- [ ] No `search.files` call keeps the main loop longer than 16 ms in
      a debug build with 100 000 cached paths: a test with a loop
      measures the dispatch for the three patterns. If that needs the
      scoring job, the answer above the threshold carries `job` and
      `state`, and `codeless ctl search.files … --wait` prints the
      final, complete matches.
- [ ] file-finder's tests pass unchanged.

## Execution notes

* **Crates:** codeless-search (`fuzzy.rs`), codeless-core
  (`commands/search_files.rs`), xtask (the bench).
* **Commands:** none new; maybe one word of the `search.files` row.
* **Depends on:** file-finder (merged).
* **Split roles:** none.
* **Model:** opus (performance, a job, a measured threshold).
* **Points:** 3.
