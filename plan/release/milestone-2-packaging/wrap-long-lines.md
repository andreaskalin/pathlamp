# Long lines of a source file wrap

As a reader
I want a long line of a source or text file wrapped to the width
so that a long comment in a SQL file can be read without scrolling
sideways.

## Refinement

* **Found 2026-11-04** by Andreas, reading a SQL file with a very long
  comment in the release build: the line is cut at the window's edge.
  `W` (`view.wrap`) did nothing there: the command acts only on the
  table or code block under the cursor (1002 `view.no_wrap_block`
  elsewhere). The option `view.wrap` (default `true`, `-S` sets it
  false, as in less) is registered and documented, but its description
  says "Not yet in effect": nothing reads it. So a source or text
  document's lines (one `line` block each) are always chopped, and
  `view.hscroll` (`,` `.` and shift-left/right) is the only way to
  see the rest.
* **Decided by Andreas, 2026-11-04: wrap by default**, as the option
  already says and as less does. With `view.wrap` true a long line of
  a `source` or `text` document is broken at the width, as a code
  block's line is when it wraps (`codeless-layout/src/code.rs`'s
  `wrap`, the gutter showing the line number on the first row only,
  blank on the rows after). With `view.wrap` false (`-S`) the lines
  are chopped and scroll sideways, as today.
* **Scrolling sideways chops, as in less** (Andreas, 2026-11-04:
  "less wraps by default, but you can scroll right, and then it
  chops"). In a document that wraps, `view.hscroll` still works: an
  offset above 0 shows every line chopped and shifted by that many
  columns, and back at offset 0 the lines wrap again. The wrap state
  itself (the option, or `W`'s choice) does not change; the offset
  decides what is drawn. The cursor stays on the same source text
  across the switch.
* **`W` outside a table or code block** flips wrapping for the whole
  document shown, for as long as the same revision is shown, as the
  per-block choice is kept; it no longer answers 1002 there. Inside a
  table or code block it acts on that block, as now. Its result names
  what it acted on (the block, or the document). The exact shape is
  the orchestrator's contract edit (`docs/command-signatures.md`,
  `view.wrap` row) before dispatch.
* **Markdown** is not changed: its paragraphs wrap already, and its
  code blocks and tables keep their own choice. Whether `view.wrap`
  false should also chop a markdown document's code blocks is not this
  story's.
* **What must keep working**: the cursor and column cursor on a
  wrapped row (`view.cursor`'s `offset`, "exact on a wrapped row"),
  the selection and `y` over a wrapped line (copying the source line,
  not the rows), search highlights across a row break, the position
  map in both directions, `view.hscroll` (above), the windowed layout's height pass, and the
  long-line guard (`source.long_line_threshold`: a guarded line wraps
  too, uncoloured).
* **Adjust against the code before dispatch** (execution guide): where
  a `line` block is laid out today, and which tests pin chopping.
* **Split roles: yes**: it touches layout's source mapping. One agent
  writes the failing tests, the orchestrator checks them red, a
  second agent implements without editing them.
* **Points:** 5. **Model:** opus for the tests (property tests on the
  map), sonnet to implement.

## Acceptance criteria

- [x] With `view.wrap` true (the default), a `source` or `text`
      document's line wider than the view is laid out on several
      rows; the gutter numbers the first row only; no row is wider
      than the view.
- [x] Property test: for any text and width, every byte of every line
      is on exactly one row, rows of a line are in order, and the
      position map round-trips (offset → cell → offset) on wrapped
      rows.
- [x] With `view.wrap` false or `-S`, lines are chopped and
      `view.hscroll` scrolls them, as before.
- [x] In a wrapping document, `view.hscroll count=8` shows the lines
      chopped from column 8 (one row per line, no row wider than the
      view), `view.hscroll offset=0` wraps them again, and the
      cursor's source line is the same before and after each.
- [x] `view.wrap` with the cursor outside a table or code block flips
      the whole document between wrapping and chopping and says so in
      its result; inside a block it acts on the block as before.
- [x] The cursor, the column cursor, a selection and `y`, and search
      highlights behave on a wrapped line as on a wrapped code-block
      line (tests through `dispatch` and `view.render`).
- [x] The option's description no longer says "Not yet in effect";
      `docs/configuration.md` and the generated `docs/commands.md`
      describe the behaviour.

## Execution notes

* **Crates:** codeless-layout, codeless-tui, codeless-config (the
  description), codeless-core if `view.wrap`'s result changes.
* **Commands:** changes view.wrap (outside a block); the option
  view.wrap comes into effect.
* **Depends on:** none.

## Adjusted (2026-11-04, against the code)

* **Where a `line` block is laid out:** `lay_out_block` sends
  `BlockKind::Line` to `codeless-layout/src/fallback.rs`:
  `source_lines` (a text line, or a source line of `token` spans, or a
  guarded line without spans) and `line_spans` (coloured input, P58).
  Neither wraps: the builder has no wrapping set. The height pass
  (`heights.rs`, `plain_line`) has a fast path that counts a printable
  ASCII line as one row; it must count rows when wrapping. The code
  block's hard wrap (`code.rs` `render`, `wrap`, `rows`) is the model;
  the compact map's linear stretches must be kept (the 5 MB line test).
* **The gutter is already right:** `codeless-tui/src/gutter.rs` numbers
  a row only when its `Line::source` starts on another line than the
  row above, and the layout is made narrower by the gutter. A wrapped
  row whose `source` is its piece of the line gets a blank gutter.
* **Layout interface (the stub of the red commit):**
  `LayoutOptions::wrap_lines: bool`, default true, the option
  `view.wrap`. Coloured input is a `text` document, so its lines wrap
  too (as `less -R` does).
* **The tui:** `view.rs` `follow_config` must read `view.wrap` into
  both views' options; `DocView` keeps the document's own choice from
  `view.wrap` (outside a block) while the same revision is shown;
  `wrap.rs` returns `{kind: "document", enabled}` outside a block. The
  hscroll of a wrapping document chops (layout with `wrap_lines` off
  while `hscroll > 0`), and `window.rs` `max_hscroll` must measure the
  lines as chopped, or nothing could scroll. `wrap_target` finds a code
  block by its `code.block` runs: a wrapped source line keeps class
  `text`.
* **Tests that pinned chopping, changed in the red commit:**
  `codeless-layout/tests/fallback.rs::a_line_block_of_token_spans_lays_out_as_the_line_without_spans`
  (now with `wrap_lines` off), `line_spans.rs::it_is_not_wrapped_as_a_paragraph_is`
  (now `it_wraps_as_a_text_line_does_not_as_a_paragraph_is`) and the
  one-row-per-line check of its property, `map_compact.rs` (its oracle
  predates wrapping: compared with `wrap_lines` off; the 5 MB line
  counts units over all rows), `heights.rs` (its parameters vary
  `wrap_lines`), `codeless-tui/tests/wrap.rs::outside_a_table_or_code_block_it_is_error_1002`
  (now `..._it_acts_on_the_document`), `mouse_click_select.rs::a_triple_click_on_a_line_wider_than_the_view_selects_all_of_its_one_row`,
  `option_toggles.rs::a_line_wider_than_the_text_column_is_cut_inside_it_and_scrolls_beside_the_gutter`,
  `search_highlight.rs::an_unscrolled_line_marks_the_matches_in_view_and_cuts_one_at_the_right_edge`
  and `::n_after_escape_marks_the_matches_again` (these four set
  `view.wrap` false), and `mouse_click_range.rs`'s property (a triple
  click selects the row clicked, P48: a line or a wrapped row's piece).
* **Tests that fail until the implementation and are not changed:**
  `hscroll.rs::a_long_source_line_scrolls_as_a_unit`,
  `hyperlink_cells.rs`'s scrolled-line tests, `search_highlight.rs`'s
  scrolled ones, `tab_width.rs::the_view_scrolls_sideways_as_far_as_the_tabs_make_the_lines_wide`
  (an offset chops, as in less); `window.rs::tests::the_widest_line_is_measured_alike_in_a_window_and_whole`
  and `window_tests::property` (the height pass); `toc_code.rs::heading_motion_steps_through_the_definitions_and_the_selection_follows`
  failed with a layout-only wrap, likely the height pass too.
* **Files the implementer touches:** `codeless-layout/src/{lib,fallback,heights}.rs`
  (perhaps `code.rs` to share its wrap), `codeless-tui/src/{view,wrap,window,hscroll}.rs`,
  `codeless-config/src/lib.rs` (the description), `codeless/src/main.rs`
  (`-S`'s help), `docs/configuration.md`, `docs/commands.md`
  (generated).
* **Fits the story; 5 points stand.** One thing it leaves open: with
  an offset, whether a line that fits moves with the others (less
  shifts every line). The existing `search_highlight.rs::lines_that_fit_do_not_move_with_the_scroll_of_the_wider_ones`
  keeps today's chopped behaviour (they stay); the new tests do not pin
  it.

## As built

* **Layout:** `Builder::set_hard_wrap` (builder.rs) makes `end()` break
  a logical line with no wrapping set by `wrap::hard_wrap_items`: hard,
  at units, whitespace kept, as `code.rs`'s `wrap`; a tab that starts a
  row is expanded again to the cells it has alone. `fallback.rs` turns
  it on for a `line` block (`source_lines`, `line_spans`) when
  `LayoutOptions::wrap_lines` is set. `heights.rs`' ASCII shortcut
  counts `ceil(cells / width)` rows when wrapping.
* **View:** `DocView.options.wrap_lines` is the document's choice,
  starting from `wrap_default` (the option `view.wrap`, read by
  `follow_config`, reset when another document is shown).
  `layout_options()` lays out chopped while the choice is off or
  `hscroll > 0` (`DocView::chops`). `ViewState::scroll_sideways`
  (used by `view.hscroll` and by landing on a location) lays out again
  when the offset crosses 0 and puts the view back on the cursor's
  source offset; `max_hscroll` measures wrapped layouts as chopped
  through the measurer.
* **Command:** `view.wrap` outside a table or code block calls
  `ViewState::set_document_wrap` and returns `{kind: "document",
  enabled}` (no `block`); inside a block as before.
* **Option, help, docs:** description of `view.wrap` and `-S`'s help
  lose "not in effect"; `docs/configuration.md` has a "Long lines"
  section; `docs/commands.md`, the man pages and completions are
  regenerated.

### Review fixes

* `scroll_sideways` measures nothing for target 0; the widest chopped
  line is cached per document, layout width and options
  (`DocView.reach`, `window.rs` `max_hscroll`), so a wrapping document
  is measured once per revision, not at every `view.hscroll`, jump or
  search.
* A search in the cursor mode lays the document out in the shape it
  had (chopped when scrolled sideways), lands on its rows, then scrolls
  to the sideways offset the view had (`search_mode.rs` `land` returns
  it; `follow` applies it with `scroll_sideways`, which keeps the place
  by source offset). `view.wrap` outside a block restores the cursor by
  its offset too.
* A tab that starts a hard-wrapped row and is wider than the row is
  split over rows as a code line's is (`wrap.rs` `hard_wrap_items`,
  `Item.mapped`: only the first piece maps).
* Tests added: `source_wrap_tab.rs` (layout), `window_tests/wrap_cost.rs`
  (`DocView.measure_probe`, test-only), `wrap_search_scrolled.rs`.
