# Milestone 3 — Fuzzy finding

Goal: find a file or a heading by typing a few characters of it, the
way a fuzzy file picker does, built on the same walked file list as
project search.

Phase: 4
Depends on: search/milestone-2.

Demo: `codeless ctl search.files pattern=arch --wait` returns
`docs/architecture.md` first (`.matches[0].path`).

## Design notes (apply to all stories)

- This milestone adds `search.files` and `search.headings`, owned by
  this track per `docs/command-api.md` and `docs/command-signatures.md`.
- Match positions are returned with every result, so a client can
  highlight the matched characters, not just show a score.
- The file list for `search.files` comes from the same walker as
  project search (milestone 2), so the two features agree about
  ignore rules and binary detection.
- The fuzzy branch of the directory and table-of-contents list filter
  is composed in the `dir.filter` command handler in `codeless-core`,
  not inside `codeless-nav`, since `codeless-nav`'s allowed
  dependencies (`model`, `fs`) do not include `codeless-search`.

## Adjusted (2026-10-19, against the code)

Each story carries its own section. What applies to the milestone:

* **The design notes, corrected.** The file list is
  `codeless_fs::walk_while` (ignore rules on, dotfiles off, `.git`
  never entered, text files only by `classify`), the walk `search.tree`
  uses, so the two agree by construction. The fuzzy branch of
  `dir.filter` is already parsed (`commands/dir.rs::Mode::Fuzzy`,
  answered 1004 `dir.fuzzy_unavailable`), and so are `pane.filter
  mode=fuzzy` in the tui (1004 `pane.fuzzy_unavailable`) and
  `prompt.open kind=files|headings` (1004 `prompt.kind_unsupported`):
  the stubs are in place, the rows of `search.files`,
  `search.headings`, `dir.filter` and `pane.filter` are in
  `docs/command-signatures.md`, and no namespace is new. A directory
  is narrowed in `commands/open.rs::DirView::visible` through
  `codeless_nav::filter_tree` (substring, the parents of a match
  kept): nav gets a predicate variant and core supplies the predicate,
  as the last note says. The table of contents and history panes
  filter in the client with `codeless_nav::filter_indices`, and
  `codeless-tui` may not depend on `codeless-search` (dependency
  table), so their fuzzy mode needs a command (question 2).
* **No fuzzy crate is in the tree**, and `THIRD-PARTY.md` has none.
  `frizbee` 0.13.0 (2026-08, MIT, SIMD, MSRV 1.89 against the
  workspace's `rust-version = "1.88"`, over-reads haystacks unless its
  `safe_read` feature is on) is what D2 and the stack table name;
  `nucleo` is MPL-2.0 (D2: no); `fuzzy-matcher` is unchanged since
  2020. A matcher of the fzf-v1 kind (a subsequence match with bonuses
  for word starts and runs, positions for free) is about 150 lines
  with its property tests. Question 1.
* **`search.files` must not walk in the main loop** (hard rule: no
  command blocks it longer than a frame; 10 000 files take longer).
  The recommended shape (question 3): the answer comes from a cached
  list at once, and the first call for a root (or `refresh=true`)
  starts the walk as a job, the answer being also the job's handle
  until the walk is done, so `codeless ctl ... --wait` prints the
  final list and the viewer re-asks as the list grows, as it re-asks
  `sym.*` after indexing (`codeless-tui/src/indexing.rs`).
* **Waves.** Wave 1: fuzzy-matcher alone (the library module and
  `text.fuzzy`). Wave 2, in parallel worktrees once it is merged:
  file-finder (`commands/search_files.rs`, new), heading-finder
  (`commands/search_headings.rs`, new), list-filter-fuzzy
  (`codeless-nav`, `commands/dir.rs`, `commands/open.rs`, the tui's
  `pane_filter.rs`). They meet in `commands/mod.rs` and the command
  lists of `codeless-core/tests/commands.rs`, `tests/discover.rs` and
  `codeless/tests/run.rs`: one line each, expected, not a conflict.
* **Split roles:** none. File names and heading text reach a client as
  JSON, and the tui draws prompt text through `status::clean`; `flat`
  and `sanitise` are not touched. A story that finds it must change
  them stops and reports.
* **No key is bound in this milestone** (tui 7 binds them), and no
  option is added.
* **Decided by Andreas on 2026-10-25: all eight as recommended (P67 in `docs/decisions.md`).**
* **Open questions for Andreas** (recommended defaults in brackets;
  "blocks" names the story that waits for the answer):
  1. The matcher: in-house, fzf-v1 style, no dependency [yes; frizbee
     stays the fallback if the ranking disappoints in use, behind the
     same `fuzzy_match` signature; the stack table's line "Fuzzy
     matching | frizbee" and D2's table then say "in-house", a one-line
     change by the orchestrator]. Blocks fuzzy-matcher.
  2. A layer-1 command `text.fuzzy pattern= candidates=[...]` giving
     `matches[] {index, score, positions}`, so the matcher is a command
     (DoD 4) and the tui's panes can filter fuzzily without a crate
     dependency [yes: one row in the signatures, owned by this track's
     `text` namespace]. Blocks fuzzy-matcher.
  3. `search.files` as a cached list plus a walk job: parameters
     `pattern`, `path?`, `refresh=false`, `limit=100`; result `matches[]
     {path, score, positions}`, `root`, `files`, `complete`, `capped`,
     and `job` with `state` while the walk runs; no `scope`, `types`
     or `visited` (the signature row names `scope=text` only, and the
     visited list is nav 5's) [yes]. Blocks file-finder.
  4. The cached list is capped at 100 000 paths (`capped: true`, the
     walk stops), a constant, not an option [yes]. Does not block.
  5. `search.headings` on a `source` document matches its definitions
     as headings (P50), with `complete` as `doc.outline` gives it; a
     document with no outline (`text`, `table`) and no open document
     give an empty list [yes]. Does not block.
  6. `dir.filter mode=fuzzy` narrows in listing order with the parents
     of a match kept, as substring mode does, and puts no `positions`
     in the directory document (its result is `—` in the signatures;
     the document model has no span for a matched character):
     highlighted characters are the finders' [yes]. Does not block.
  7. How a reader chooses fuzzy filtering in a pane: by the command
     (`pane.filter mode=fuzzy`, so through the `:` prompt) in this
     milestone; an option `pane.filter_mode` read by the `f` prompt
     goes to the backlog [yes]. Does not block.
  8. Case: smart, as search 1 (insensitive unless the query has an
     upper-case letter) [yes]. Does not block.
* **Points 13 → 16**: fuzzy-matcher 3 → 4 (the command), file-finder
  5 → 6 (the job and the cache), heading-finder 2, list-filter-fuzzy
  3 → 4 (three panes and nav's predicate). The track README's total
  (57) is the orchestrator's to update.

## Stories

* [x] [Fuzzy matching](milestone-3-fuzzy/fuzzy-matcher.md) — 4 pts
* [x] [Finding files](milestone-3-fuzzy/file-finder.md) — 6 pts
* [x] [Finding files stays within a frame](milestone-3-fuzzy/files-within-a-frame.md) — 3 pts
* [x] [Finding headings](milestone-3-fuzzy/heading-finder.md) — 2 pts
* [x] [Fuzzy option for list filters](milestone-3-fuzzy/list-filter-fuzzy.md) — 4 pts

Total: 19 pts (files-within-a-frame split off file-finder)

## Milestone end

* **Mutants (2026-10-26, gaps closed 2026-10-27):** 275 mutants on the
  files the `search/m3:` commits changed: 22 missed. After a test pass
  (tests only, merged): 10 killed by new tests (the matcher's sentinel,
  case folding outside ASCII, tie placement; the walk's batch size and
  interval, by unit test; the 2 000-path scoring boundary), 12
  equivalent (`in_order` is a pre-filter that `bounds()` repeats; `*`
  and `/` by `GAP_EXTEND` = 1; `> NONE` against `>= NONE`, where `NONE`
  never wins; a table resized to its own length; `search.headings`'s
  guard, whose call can fail only with `doc.no_current`). No gap left.
  The tie tests pin current behaviour, not a stated rule.
* **Demo:** waits for Andreas (the file and heading finders).

* **Demo passed** (Andreas, 2026-10-31, a release build of `main`): `search.files pattern=arch` gives `docs/architecture.md` first; `g f` and `g t` in the viewer. Milestone ticked.
