# Milestone 7 — Search and pick UI

Goal: project search results on screen as they stream in, and the
fuzzy finders for jumping straight to a file or a heading by typing a
few characters of it.

The stories here draw what `search/milestone-2` and
`search/milestone-3` compute. They consume those milestones' design
notes and do not repeat them, and they follow the patterns established
earlier in this track.

Phase: 4
Depends on: tui/milestone-4, search/milestone-3.

Demo: search the project for a word; results stream in; open one; step
to the next result without returning to the list.

## Design notes (apply to all stories)

* **A project search's results are an ordinary document.** `search/
  milestone-2`'s `results-document` story already produces a document
  of kind `results`, grouped by file, each match a link
  (`docs/architecture.md`, "Document model": "A directory listing and
  a search result list are documents, so history, marks, search and
  selection work in them without special cases"). This milestone draws
  that document kind with the same generic document-view machinery
  `tui/milestone-1` built, plus the grouping its layout carries.
* **Streaming is job progress.** `search.tree` (`search/milestone-2`)
  returns a job at once and reports `search.progressed` and
  `search.finished` events as matches are found. This is the first
  story in this track to redraw in response to a subscribed event
  rather than a command's own return value; the event subscription
  itself is `core/milestone-2`'s `events-over-socket` machinery, used
  here in-process.
* **"Next result" extends `view.goto`, it does not add a namespace.**
  `tui/milestone-2`'s `link-focus` story already extends `view.goto`
  with `target=link`; `results-view` extends it again with
  `target=result direction=next|prev`. Which results document and
  index is "active" is client-side bookkeeping — view state belongs to
  the client (`docs/architecture.md`, "Views and clients") — so
  stepping through results while a different file is on screen needs
  no new core state and no new namespace.
* **The finders are the command prompt's `kind`, not a new UI.**
  `file-finder-ui` and `heading-finder-ui` open the same `prompt.open`/
  `prompt.edit`/`prompt.accept`/`prompt.abort` machinery
  `tui/milestone-4` built, with `kind=files` and
  `kind=headings`, adding only a live candidate list rendered
  with the fuzzy match's highlighted positions. This is why the
  milestone depends on `tui/milestone-4` rather than only on the
  search track.

## Adjusted (2026-10-19, against the code)

Each story carries its own section. What applies to the milestone:

* **Most of the first design note is built.** `search.tree` makes
  `results:search.tree` current at job start (a jump with a history
  entry), the document grows in place through `Open::reload` one
  revision per batch (search 2, results-document), and that raises
  the session's generation, which `view::follow` (`codeless-tui/src/view.rs`)
  reads in every turn of the loop after `collect_jobs` and `grow`
  (`front_end.rs::dispatched`, `Session::collect_jobs`): today's
  viewer already draws the list as it fills, keeps the cursor where
  the reader put it, and `view.goto target=link`, `view.follow` and
  `nav.back` open a match and come back. No event subscription is
  needed for the streaming; one is needed only for the status line.
  There is no grouped drawing to add: file lines and match lines are
  `line` blocks with links (P60, question 5), and a heading block per
  file stays an option for later.
* **The second note, corrected.** In-process subscriptions exist and
  have a pattern: `indexing.rs` (`sym.*`, with `reask`), `toc.rs`
  (`sym.upgraded`), `reload.rs`, `implicit.rs`, each a
  `subscribe_in_process` once and a `refresh` in the turn. The cap is
  search-budget's: `search.finished` carries the job's `Status`, and
  `capped` sits in its `result`.
* **The third note, corrected.** `nav.follow` takes a link id of the
  *current* document, so stepping from one matched file to the next
  cannot use it. The step reads the match links of
  `results:search.tree` from the session and calls `nav.goto` with the
  match's path, line and column: a jump, history pushed, the results
  document never current in between (results-view).
* **The fourth note holds**, with two additions: a kind that starts a
  project search is missing (`prompt.open kind=` is `command | search
  | filter | find | files | headings`; question 9), and the prompt
  draws candidates in columns above its row (`prompt.rs::candidate_rows`,
  four rows, for `tab`): a finder needs a list, one per row, with a
  selection and the matched characters set apart, and keys to move
  the selection (question 11). `prompt.open kind=files|headings` is
  parsed today and answers 1004 `prompt.kind_unsupported`.
* **Keys** are new in this milestone, on safe keys with no modifier,
  and every bound command string needs a row in `profiles/labels.toml`
  (`keys.lint`). The `g` prefix is free in the vi and emacs profiles
  (vi: "`g` is only ever a sequence prefix"; emacs: "a bare `g` is not
  bound"); in less `g` is a key, and the profile's own prefix is
  `esc` (`esc u`, `esc v`). Question 10.
* **Waves.** None in parallel: all three stories edit `prompt.rs`, the
  three profiles and `labels.toml`. Order: results-view (needs search
  2 with search-budget, not search 3, so it can run beside search 3's
  wave 2), then file-finder-ui (needs fuzzy-matcher and file-finder),
  then heading-finder-ui (needs heading-finder).
* **Split roles:** none. Nothing here touches sanitising (file names
  and heading text are drawn through `status::clean`, which replaces
  control and bidi characters one for one, so match positions stay
  valid), layout's source mapping or the main loop; the subscriptions
  follow `indexing.rs`.
* **Decided by Andreas on 2026-10-25: 9–13 as recommended (P68 in `docs/decisions.md`).**
* **Open questions for Andreas** (recommended defaults in brackets;
  numbered after search 3's eight):
  9. A prompt kind for a project search: `prompt.open kind=project`,
     `prompt.accept` runs `search.tree pattern=<line>` with the
     defaults (`subtree`, no `path`: the current document's project,
     or from the results document the project last searched), its own
     history ring in the client [yes; one value added to the
     `prompt.open` row]. Blocks results-view.
  10. Keys: vi and emacs `g /` project search, `g n` / `g p` next and
      previous result, `g f` file finder, `g t` heading finder; less
      `esc /`, `esc n` / `esc p` (less's own `ESC-n` is "search across
      files"), `esc f`, `esc t` [yes]. Does not block: profiles are
      data, and the defaults are used until Andreas says otherwise.
  11. A key context `pick`, on top of `prompt` while a `files` or
      `headings` prompt is open and falling through to it, binding
      `up`/`down` (aliases `ctrl-p`/`ctrl-n`) to a new action
      `prompt.edit action=select direction=prev|next`, so that `up` in
      a finder moves the selection and in the other prompts recalls
      history, without overloading `history` (P44 rejected such an
      overloading) [yes: the context joins `Context::ALL`, the
      profiles, `docs/configuration.md`'s list and the architecture's;
      the action joins the `prompt.edit` row as P37 and P42 added
      theirs]. Blocks file-finder-ui.
  12. The status line while a project search runs: `searching: N
      files, M matches` from `search.progressed`, then `N matches in M
      files`, `capped at N matches` or `search cancelled` from
      `search.finished`, as a message [yes]. Does not block.
  13. Accepting a finder is a jump through `nav.goto` (a file: its
      path, line 1; a heading: the current path and the heading's
      line), so `nav.back` returns; `doc.open` and `view.goto` push no
      history [yes]. Does not block.
* **Points 13 → 16**: results-view 5 → 7 (the prompt kind, the status
  line, the step), file-finder-ui 5 → 6 (the `pick` context and the
  `select` action), heading-finder-ui 3. The track README's total
  (207) is the orchestrator's to update.

## Stories

* [x] [Enter opens the result on the cursor line](milestone-7-search-pick/results-enter.md) — 2 pts
* [x] [Results view](milestone-7-search-pick/results-view.md) — 7 pts
* [x] [File finder](milestone-7-search-pick/file-finder-ui.md) — 6 pts
* [x] [Heading finder](milestone-7-search-pick/heading-finder-ui.md) — 3 pts
* [x] [Finder fixes found by the mutants](milestone-7-search-pick/finder-fixes.md) — 1 pt (added 2026-10-27)

Total: 19 pts

## Milestone end

* **Mutants (2026-10-26, gaps closed 2026-10-27):** 206 mutants on the
  files the `tui/m7:` commits changed: 28 missed, 32 timeouts (caught
  in effect). The 28 after a test pass (tests only, merged):
  * 21 killed by new tests in codeless-tui (`results_view.rs`,
    `file_finder.rs`, `heading_finder.rs`, `prompt/finder.rs`'s test
    module) and codeless-core (`links_implicit.rs`);
  * 6 equivalent: `reanchor_origin`'s `&&` (the origin is read only
    for kinds where both forms agree), `results.rs`'s `step` `>` to
    `>=` twice (`count=0` returns before `step`), `finder.rs`'s
    `refresh` `>` to `==`/`>=` (only how often an identical
    `search.headings` is asked again), `announce` to `()` (likely:
    `refresh` tells the same message one step later);
  * 1 still missed: `prompt.rs`'s `register`, the `!` in the branch
    after a failed finder open; no session can make the finder open
    fail, so it needs no test until one can.
  Two findings went to finder-fixes.
* **Demo:** waits for Andreas (`g /`, `g n`, `g f`, `g t`).

* **Demo passed** (Andreas, 2026-10-31, a release build of `main`): `g /` then a word: the list shows at once and fills; Enter opens a result; `g n`/`g p` step without the list (`g p` stops at the first match, no wrap). Milestone ticked.
