# The crates 0.3 did not wait for get a mutation test in bounds

As a maintainer
I want `cargo mutants` run where an untested behaviour costs most
so that the real gaps are known without days of machine time.

## Refinement

* **Decided** (Andreas, 2026-12-31): pathlamp-term, -platform, -fs and -text are run before 0.3 (three stories in release 5), the others after the release. pathlamp-tui and pathlamp-core are **not** run as a whole, not in small pieces either: some 140 hours is not feasible.
* **Run whole:** pathlamp-markdown, -layout, -draw and -search, on the code changed since v0.1.0 (`cargo mutants --in-diff`), about 6 hours.
* **One sample of pathlamp-tui and pathlamp-core,** with a time limit of one afternoon: 4 hours, some 150 mutants, in the parts where a fault that nobody notices costs most: what is sent and copied, what opens a file or starts a program, and the places after a reload. When the time is up it is done, whatever is left.
* The runs are in the afternoon, one heavy run at a time over all sessions.
* This story is the runs and the reading of the survivors. The tests for the gaps become stories of their own, by crate, none over 8 points; what sanitises or maps to the source comes first.

## Acceptance criteria

- [ ] A table here: crate, tried, missed, timeouts, and the commit; for the sample also which files, and what was not reached.
- [ ] Each survivor is judged against all crates' tests, and the real gaps are filed as stories.

## Execution notes

* **Crates:** none changed.
* **Points:** 5, for the runs and the reading. **Model:** sonnet.
