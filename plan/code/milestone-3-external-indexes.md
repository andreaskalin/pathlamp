# Milestone 3 — External indexes

Goal: use an index the project already has, instead of settling for
Tier 1's name matching alone. This is Tier 2: read-only, auto-detected,
never required, and never trusted blindly — an index can be stale, and
this milestone is the first place pathlamp has to say so.

Phase: 5
Depends on: code/milestone-2. Milestone 5 (tree-sitter) is
independent: it changes which source answers inside tier 1, below the
provider interface built here.

Demo: in a project with a `.codegraph/` directory,
`pathlamp ctl sym.callers name=dispatch --wait` lists the callers.

## Design notes (apply to all stories)

* One provider interface. Every tier — tier 1 from milestone 2 (the
  scope source, or tree-sitter per language with milestone 5's
  feature; one `SymbolSource`, one provider), and each external index
  this milestone adds — is a provider behind the same interface,
  merged by rank when more than one has an answer, and the existing
  `sym.*` commands are how a caller reaches them; no new namespace is
  added for "external" answers specifically. Results keep saying which
  source answered in `source` (`tags`, `codegraph` join `scopes` and
  `tree-sitter`).
* `tags`: the extended tags format is tab-separated, sorted and
  binary-searchable. There is no established Rust reader crate
  (`docs/research/code-intelligence.md`, section 3: searches found
  only generators and wrappers); a reader is written for this project,
  roughly 200 lines per the research's estimate.
* The `ctags` on Andreas's machine is GNU Emacs's `etags-ctags`, not
  Universal Ctags, and rejects `--fields` and `--output-format=json`.
  Detect Universal Ctags by probing its actual behaviour (does it
  accept `--fields` and emit the extended format's expected columns),
  never by trusting the program name `ctags` alone.
* codegraph (`colbymchenry/codegraph`, MIT) keeps its data in
  `.codegraph/codegraph.db`, a SQLite database whose schema changed
  from version 4 (installed on Andreas's machine) to version 9
  (upstream) — the schema is not a contract this project can rely on
  staying still.
* codegraph is used through its command line with `--json`, never by
  reading the database directly: reading SQLite would need a bundled C
  library (`rusqlite`, breaking the no-C-dependencies default build)
  and would bind this project to a schema already shown to drift. The
  cost is the CLI's own start-up time, unverified in the research
  (marked CNV, since codegraph bundles its own Node runtime); measuring
  it is part of `codegraph-provider`.
* Any external index can be stale relative to the files it describes.
  Its timestamp is compared against the files it covers, and staleness
  is surfaced, not hidden — a reader trusting a two-day-old index for a
  file edited an hour ago needs to know.
* SCIP is the best precise offline format but needs conversion to a
  lookup structure this project does not yet have; it stays in the
  backlog, not part of this milestone.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-3-external-indexes/notes.md).

## Stories

* [x] [Symbol providers](milestone-3-external-indexes/provider-interface.md) — 5 pts
* [x] [Answers that arrive later](milestone-3-external-indexes/later-answers.md) — 5 pts (3 before 2026-11-15)
* [x] [Reading tags files](milestone-3-external-indexes/tags-provider.md) — 4 pts
* [x] [Using codegraph](milestone-3-external-indexes/codegraph-provider.md) — 4 pts (5 before 2026-11-15)
* [x] [Callers and callees](milestone-3-external-indexes/call-hierarchy.md) — 5 pts (4 before 2026-11-15)
* [x] [Stale indexes](milestone-3-external-indexes/staleness.md) — 3 pts
* [x] [code 3's surviving mutants: the index crate](milestone-3-external-indexes/code-3-mutants-index.md) — 5 pts (milestone-end mutants, 2026-12-08)
* [x] [code 3's surviving mutants: core and the tui](milestone-3-external-indexes/code-3-mutants-core.md) — 3 pts (milestone-end mutants, 2026-12-08)

Total: 34 pts (26 before the mutants stories of 2026-12-08; 24 before the re-check of 2026-11-15)
