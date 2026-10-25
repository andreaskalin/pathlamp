# Fuzzy option for list filters

As a keyboard user
I want the generic list filter to accept a fuzzy mode
so that filtering a directory or table-of-contents pane works the same way file-finding does.

## Refinement

* The navigation track's generic list filter (`nav/milestone-3`,
  `filter-and-find` — used by `dir.filter` and the table-of-contents
  pane) gains a `mode = substring | fuzzy` parameter.
* The fuzzy branch is composed in the `dir.filter` command handler in
  `codeless-core`, calling `codeless-nav`'s existing list model for
  substring mode and `codeless-search`'s `fuzzy_match` for fuzzy mode
  — not inside `codeless-nav` itself, since its allowed dependencies
  (`model`, `fs`) do not include `codeless-search`.
* `dir.filter text=... mode=fuzzy` ranks and narrows entries by fuzzy
  score instead of a case-insensitive substring test.
* Fuzzy-mode entries carry `positions` for highlighting, matching
  `file-finder` and `heading-finder`.
* Clearing a fuzzy filter restores the full list and cursor exactly as
  it does for substring mode; this story does not change that
  contract.
* `mode` defaults to `substring`, so callers that omit it see no
  behaviour change from before this story.

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.**
  * `dir.filter` (`crates/codeless-core/src/commands/dir.rs::filter`)
    parses `mode` already (`Mode::Substring | Fuzzy`) and answers 1004
    `dir.fuzzy_unavailable` for `fuzzy`. The filter is kept in
    `commands/open.rs::DirView.filter: Option<Filter { text, before }>`
    and applied in `DirView::visible` through
    `codeless_nav::filter_tree(nodes, text)` (`codeless-nav/src/directory.rs`):
    a substring test per entry name, the parents of a match kept.
    Clearing (`before`, the cursor's entry and line) is independent of
    the mode and stays as it is.
  * `pane.filter` (`crates/codeless-tui/src/pane_filter.rs`) parses
    `mode` too and answers 1004 `pane.fuzzy_unavailable`; `dir` hands
    the text to `dir.filter`, `toc` and `history` keep a `filter`
    string and narrow at draw time with `codeless_nav::filter_indices`
    (`toc.rs::Toc::visible`, `history.rs`). The tui depends on
    `codeless-nav` but may not depend on `codeless-search`.
  * The matcher: `codeless_search::fuzzy::fuzzy_score` for one name,
    and the command `text.fuzzy` (fuzzy-matcher) for a list.
* **What the story got wrong or left open.**
  * "Ranks and narrows": a directory listing is a tree in listing
    order, and re-ordering it by score would break the parents and
    children; fuzzy mode narrows and keeps the order, as substring
    mode does (milestone question 6).
  * `positions` have nowhere to go: `dir.filter` returns `{}`, and a
    directory document's `line` blocks have no span for a matched
    character. They are dropped here; the finders carry them.
  * The toc and history panes are in the tui, where `fuzzy_match`
    cannot be called: they ask `text.fuzzy` when the filter is set and
    keep the indices it returns.
* **What changes.**
  * `codeless-nav`: `filter_tree_with(nodes, keep: &dyn Fn(&str) ->
    bool)`; `filter_tree` is it with `matches`. Nav stays free of
    `codeless-search`.
  * `codeless-core`: `Filter` gains `mode`; `DirView::visible` passes
    `filter_tree_with` a predicate from the mode: `matches` for
    substring, `fuzzy_score(text, name).is_some()` for fuzzy (core may
    use `codeless-search`). `dir.filter` stores the mode; the 1004
    goes; a new filter with another mode replaces the old one as a new
    text does; clearing is unchanged.
  * `codeless-tui`: `pane.filter mode=fuzzy`: `dir` passes `mode` on
    to `dir.filter`; `toc` and `history` dispatch `text.fuzzy` with
    the entry texts (heading texts; history rows' names as they are
    filtered today) and keep the matching indices in document order
    (`Toc::set_filter(text, kept)`), used by `visible` instead of
    `filter_indices`; the 1004 goes. The `f` prompt still sends
    substring (question 7); fuzzy is reached by the command.
  * The command descriptions of `dir.filter` and `pane.filter` lose
    "not available yet".
* **Files touched:** `crates/codeless-nav/src/directory.rs` (and its
  tests), `crates/codeless-core/src/commands/open.rs` (`Filter`,
  `visible`), `commands/dir.rs`, `crates/codeless-tui/src/pane_filter.rs`,
  `toc.rs`, `history.rs`, tests `crates/codeless-core/tests/dir.rs`
  (fuzzy cases beside the substring ones) and
  `crates/codeless-tui/tests/pane_filter.rs`.
* **Split roles:** none.
* **Points 3 → 4**: three panes and the tui's command path, besides
  the directory.
* **Model:** sonnet.

## Acceptance criteria

- [x] `dir.filter text=ac mode=fuzzy` on a directory holding
      `architecture.md`, `a.rs` and `README.md` keeps exactly the
      entries whose name holds an `a` and later a `c`
      (`architecture.md`), in listing order, and `doc.blocks` shows
      them; the same text in substring mode keeps nothing.
- [x] In an expanded tree, a fuzzy match inside an expanded directory
      keeps its parents, as substring mode does; the order is the
      listing's, not by score.
- [x] `dir.filter` with `mode` omitted and with `mode=substring`
      behave as before: the existing tests in
      `crates/codeless-core/tests/dir.rs` pass unchanged.
- [x] Clearing a fuzzy filter (`text=""`) puts the cursor back on the
      entry it was on before filtering began, as for substring mode;
      a fuzzy filter replacing a substring one, and the reverse, keep
      `before`.
- [x] `codeless ctl dir.open path=...` then `codeless ctl dir.filter
      text=ac mode=fuzzy` then `codeless ctl doc.blocks` against a
      headless server shows the narrowed listing (black box).
- [x] On the virtual client, `pane.filter text=stn mode=fuzzy
      name=toc` lists the headings `text.fuzzy` keeps (`Design
      stances`, not `Milestones`) in document order in `view.render`,
      and clearing lists them all; the same for `name=history` on its
      rows; `pane.filter mode=fuzzy name=dir` with the pane focused
      narrows the directory as `dir.filter mode=fuzzy` does.

## Execution notes

* **Crates:** codeless-nav (the predicate variant), codeless-core
  (`dir.filter`, the directory view), codeless-tui (`pane.filter`),
  codeless-search (`fuzzy_score`, through core; `text.fuzzy`, through
  the tui)
* **Commands:** `dir.filter`, `pane.filter` (`mode=fuzzy` now works;
  no new command)
* **Depends on:** fuzzy-matcher, nav/milestone-3
* **Model:** sonnet

## As built

* `codeless-nav`: `filter_tree_with(nodes, &dyn Fn(&str) -> bool)`;
  `filter_tree` is it with `matches`.
* `codeless-core`: `Filter` gained `mode` (`FilterMode`, internal);
  `DirView::visible` uses `fuzzy_score(text, name).is_some()` for
  fuzzy. `dir.filter` stores the mode, the 1004 is gone. Narrowing is
  in listing order with parents kept, no `positions` (questions 6).
* `codeless-tui`: `pane.filter mode=fuzzy` passes `mode` to
  `dir.filter` for `dir`; for `toc` and `history` it dispatches
  `text.fuzzy` over the heading texts / row file names and keeps the
  returned indices sorted into list order (`set_filter(text, kept)`,
  `texts()` / `names()`). The `f` prompt still sends substring
  (question 7); no `pane.filter_mode` option (backlog). Smart case
  (question 8) comes from the matcher: an upper-case letter makes the
  whole text exact.
* Tests: `crates/codeless-core/tests/dir.rs` (fuzzy cases; the old
  "unavailable" test became `filter_needs_a_directory`),
  `crates/codeless/tests/ctl.rs` (`fuzzy_filter_a_directory_over_ctl`,
  the black-box criterion), `crates/codeless-tui/tests/pane_filter.rs`
  (the old "error until search 3" test replaced by five fuzzy tests).
  The story's `Design stances` example is not in that test's fixture;
  the toc test uses `rsk` on the fixture's `Risk` headings instead.
* Deviation: the core red commit's expected names for the expanded
  tree lacked the two-space indent of nested entries and one smart-case
  case used a lower-case second letter; both expectations were fixed in
  the implementation commit.
