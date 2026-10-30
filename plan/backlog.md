# Backlog

Ideas that are part of the vision but not scheduled. An idea moves into
a track when it earns a milestone. Each entry says why it waits.

## Content

Priority after 0.3 (Andreas, 2026-10-27; `README.md`, Phases): mermaid,
then mathematics, then images, then the rest.

* **Images** in the terminal (kitty graphics, sixel). Waits because
  images need zellij 0.45.0 or later on the remote host, do not work
  over mosh, and the usual library links a C library by default. The
  first release shows `[image: alt]` with a link. The layout has an
  image renderer interface so this can be added without redesign.
* **Mermaid diagrams and mathematics.** markless carries typst, resvg
  and a mermaid renderer as unconditional dependencies. They depend on
  images, above.
* **Notebooks** (`.ipynb`) and **manual pages** as document kinds.
* **Reading width**: an option such as `view.max_width` that caps the
  width paragraphs are laid out to (left-aligned or centred), so a
  200-column terminal stays comfortable to read. Wanted by Andreas
  (2026-10-05), not urgent; it is a `LayoutOptions` field like
  `join_lines` (tui 8).
* **A markdown file as its source**: a toggle that shows the file as
  the text it is, markup and all (the targets of links, the fences,
  the table pipes), and back to the rendered view at the same place.
  Wanted by Andreas (2026-10-11), low priority. Once source files are
  documents (code 1) it is the same file opened as kind `source` with
  language `markdown`, so mostly a command to switch and a position
  to carry over.
* **PDF text.** Better handed to another program (`open-with`, ext 2).
* **Large files beyond memory**: a paged text store that loads a file
  in bounded pages and a lazy line index, so a gigabyte log opens
  without being read whole. Waits because it is a document-model
  change (`TextStore` holds the whole text); markdown 5 makes layout
  compact and viewport-sized instead, which covers files that fit in
  memory (P58, 2026-10-15).

## Editing

* **Markdown editor.** The owner expects editing through an external
  program first, and possibly plugins. Editor handoff (ext 2) covers the
  first. A plugin that edits would be a client of the socket (ext 5)
  that owns its own buffer; codeless itself stays read-only.
* **Small edits in place** (tick a task list item, fix a typo). Waits
  because it is the first step to becoming a worse Helix. If it is ever
  done, it is a user command that rewrites the file and lets codeless
  reload.

## Code

* **Debugger.** The Debug Adapter Protocol is the route. A large
  subsystem, and far from navigation.
* **SCIP provider.** The most precise offline index format. Waits
  because the index is one large file that must be converted into a
  lookup structure first.
* **Warm language server daemon**, keeping servers alive between
  invocations. Prior art: lspmux. Waits for code 4 and for evidence that
  start-up time hurts.
* **More language server requests**: call hierarchy, type hierarchy,
  semantic tokens, folding ranges, document links.
* **Tree-sitter highlighting**, per language, where it is clearly better
  than syntect. With the feature `tree-sitter` (code 5) the grammars
  are in the release binary already; what waits is the evidence.
* **User-supplied `.sublime-syntax` files** from the configuration
  directory, so a language two-face lacks gets highlighting and, with
  a rule file, an outline without a rebuild. Waits because syntect
  loads YAML syntaxes through `yaml-rust`, unmaintained (P34: revisit
  if codeless loads syntaxes at run time); the rule file alone covers
  every syntax two-face bundles (code 2, user-rules).
* **Identifiers in code and in comments as links**: a verified call
  site or a name in a comment as an `implicit-symbol` link, so `f`
  and `enter` follow it. Waits because a source line is one `token`
  span and links need a span of their own; `g d` on the cursor (code
  2) covers the key, and extents from tree-sitter (code 5) make
  comments findable.
* **The index follows the file watcher**: a changed file re-indexed
  without a new `sym.index`. Waits for markdown 5's watcher to be in
  the session; until then the next `sym.index` re-reads changed files
  by mtime and size (code 2, symbol-index).
* **The enclosing symbol in the breadcrumbs** of a source file, as the
  heading trail is for markdown. Needs extents (code 5).
* **Partial outlines**: a progress event carrying symbols, so a
  20 000-line file's outline lands before its colours. Waits for
  evidence that the job's result is too late (code 2, source-outline;
  code 5, tree-sitter-symbols).
* **Structural search** with ast-grep (MIT).
* **GNU Global and cscope providers.**

## Terminal

* **Kitty keyboard protocol**, opt-in. Waits because a viewer does not
  need it, zellij passes only its first level, tmux has no native
  support, and it must be undone on every exit path.
* **termina** as terminal back end. Helix has moved to it. It is young.
* **Windows as a first-class platform.**
* **GNU screen.** Its behaviour is unverified in the research.
* **A theme of one's own.** A colleague of Andreas's asked (2026-10-19)
  for other colour palettes. `codeless-theme` already parses a theme
  file (`Theme::from_toml`: a base, and per class `fg`, bold, italic,
  underline, strikethrough, reverse), but no option or command loads
  one; the viewer knows only `dark` and `light`. Mostly the wiring: an
  option naming a built-in theme or a file, read as the configuration
  is. The built-in themes use the terminal's 16 named colours, so they
  already follow the reader's own palette; a user theme with `#rrggbb`
  is the opt-in away from it. Small; a story when wanted.
* **Text in other sizes** (kitty's text sizing protocol, OSC 66): the
  same colleague asked for a smaller or larger size for metadata, and
  headings could use it too. Waits because only kitty has it, zellij
  and tmux do not pass it (so not on Andreas's own chain), and scaled
  text takes a block of cells (scale 2 is two rows and twice the
  columns), so the layout must count it; the core stays free of rows
  and columns. Opt-in, and plain text wherever the terminal lacks it.

## Navigation

* **Type to find a link, an entry, a heading**: a prefix key, then
  typing narrows incrementally to the links on screen whose text
  matches, and `enter` follows the one left (or the first); the same
  in the directory pane and the contents pane, where it moves the
  selection as you type. Wanted by Andreas (2026-10-11) after using
  `f <char>` in the cursor mode: hints (`f`) need you to read a label,
  typing the link's own text does not. The panes have `f` (filter) and
  `/` (find) already; this is the same idea for links in the document,
  and one way of doing it everywhere.

* **Resume where I was** (persistent sessions): after a `q` pressed
  by accident, or the next morning, come back to the document, the
  place in it and the history I had. Wanted by Andreas (2026-10-12).
  The pieces exist: a `Location` carries `view` (`top_line`,
  `hscroll`) and an anchor for finding the place again in a file that
  changed, and history and marks are made of locations. What it needs
  is a state file per project (or per directory codeless was started
  in) under the state directory, written on quit and on a timer, and a
  way back in: `codeless --resume` (or `codeless` with no file), and
  perhaps a "reopen last" on the first screen. To decide then: what a
  session is keyed by, whether marks and the search history come
  along, and whether `q` on a session with history should ask or
  just be undoable this way. Waits only for its turn; nothing blocks
  it.
* **The column of `FILE:LINE:COL`**: the command line parses the
  column (`crates/codeless/src/opening.rs`, `Target::Line { col }`)
  and the viewer opens at the line only. Andreas's idea (2026-10-13):
  mark that character, as a compiler's error location is marked,
  without entering the cursor mode. Waits for a way to show one place
  that is neither the cursor nor a selection; `view.cursor col=`
  would turn the column cursor on.
* **The key sheet's titles all alike, and no header rule.** The sheet
  is a markdown table, so the first group of each column reads as a
  column heading and the others as sub-sections (Andreas,
  2026-10-13). Three routes were looked at, with what each costs, in
  `docs/research/key-sheet-layout.md`. **An open question, not
  decided:** the cheapest route gives up the table, and Andreas likes
  how the table adapts to the width; the route that keeps it changes
  the document model. Decide from the research note when this is
  taken up. With it or after it: **a blank line above each group
  title** (Andreas, "not now"); the sheet is no longer held to 80x24
  (P56), so the rows are there to spend.
* **Delimited files without a header line.** A CSV or TSV with no
  header has its first record taken for one. Needs a way to say so, a
  table without a header in the model, and column numbers as the
  record view's labels (`docs/research/key-sheet-layout.md`, last
  section). Andreas meets such files; not asked for yet.
* **Multi-line regular expressions** in search.
* **Two documents side by side.**
* **Miller columns** as an alternative directory view.

* **Regex search from the prompt.** Wanted by Andreas (2026-10-14).
  The engine has it (`search.start`, `search.filter_lines` and
  `search.tree` take `mode=regex`, search 1), but `/` and `?` always
  open a plain search and no option or key in the prompt switches.
  Ways: an option `search.mode` (default plain, or regex as in less,
  whose patterns are regular expressions and where `^R` at the start
  makes one literal); a key in the search prompt that toggles the
  mode, shown in the prompt; or a prefix. An invalid pattern already
  answers `pattern_valid: false`. Needs a decision on the default and
  the key; a 2-point story in search 1's style.
* **Line numbers in markdown.** Wanted by Andreas (2026-10-17, nav 4's
  demo; "I want, but not now"). `#` (`view.line_numbers`) draws a
  gutter for source and text files only; in a markdown file it does
  nothing, silently, although the status line shows the source line.
  Rendered markdown has no one row per source line (wrapped paragraphs,
  tables, markup that renders nothing), so the gutter would show the
  source line on the first row that line starts, and blank otherwise.
  At least `#` should say why it does nothing until then.
* **Copying a mouse selection with the terminal's copy key.** Andreas
  (2026-10-17) wants codeless to keep the mouse, and might later want
  `ctrl+shift+c` to copy. kitty takes that chord for itself, so two
  ways: bind `ctrl+shift+c` to `sel.yank` as an alias and tell the
  user to let the chord through in the terminal's configuration; or an
  option that copies a mouse selection when the drag ends (as tmux and
  X's primary selection do), with no key and no terminal setup. A small
  story either way; copy on select is off by default (Andreas,
  2026-10-17: people select text without meaning to copy it, and a
  sensitive text would land in a clipboard history). His
  habits come from xterm and gnome-terminal: `ctrl-ins` to copy and
  copy on select; `ctrl-ins` could be an alias of `sel.yank` too, where
  the terminal passes it. Meanwhile kitty's own selection works with
  shift held while dragging (and kitty's `copy_on_select` option).
* **Finding the match a search moved to.** After `/`, it is hard to
  see where on the screen the match is (Andreas, 2026-10-28). Today
  every visible match is drawn reversed alike
  (`crates/codeless-tui/src/search_marks.rs`), and the core knows
  which one is current (`search.start` and `search.update` answer
  it as `match`). Ideas: a short flash on the
  current match after each jump; a marker in a side column on its
  row; and, cheapest, a style of its own for the current match, as
  vim and less give it. Related to the column of `FILE:LINE:COL`
  above (one place shown that is neither the cursor nor a selection).
  Not decided which.
* **Search history across sessions**, as less keeps it in
  `~/.lesshst` (Andreas, 2026-10-28). The `/` and `?` prompt's history
  ring (`crates/codeless-tui/src/prompt.rs`, tui 4) lives in memory
  for the session, and it is gone when codeless quits. Project search
  already keeps its queries on disk (`search.history`, search 2), in
  the state directory, per project. To decide: per project or one
  file for all, as less does; which prompt kinds are kept (search,
  filter, go-to); and the cap. Related to "Resume where I was" above.
* **Say when a file cannot be watched.** On 2026-10-28 a viewer
  started while the system's inotify watches were used up (another
  program held 440 000 of 524 288) and never reloaded its file
  (Andreas). `Watch::sync` (`crates/codeless-core/src/watch.rs`)
  drops the error of `Watcher::watch` silently; it tries again after
  each dispatch, so a key press after the watches are free starts the
  watch, but nothing tells the reader. Wanted: a status message (or a
  mark in the status line) while a shown file is not watched, naming
  the reason (`inotify watch limit reached`), and the same in
  `doc.info`. A failed `Watcher::new` (instance limit) gives up the
  poster for good today: it should be retried too. Small; a bug fix
  in nav or core.
* **Follow mode** as `less +F`: a reader on the last line of a growing
  document (a pipe still being written, a log) follows its end.
  Waits until asked for; stdin-streaming (markdown 5) keeps the
  reader's place instead (P58, 2026-10-15).

## Agents

* **Review queue**: a list of what an agent changed since the reader
  last looked, ticked off as it is read.
* **Annotations**: notes on a location, sent to the agent together.

## Upstream

* **File the markless issues** (link hints beyond nine, filter in
  panes, Ctrl-Z, table reflow, history). The earlier idea review
  recommended it. It costs little, but the project has had no commit
  since 2026-05-17, and five issues and two pull requests are
  unanswered since then.

## Internals

From an external review (Codex, 2026-10-06).

* **Typed command facade.** The TUI and `codeless render` call commands
  by name with `json!` parameters and parse results by hand (a local
  `Parsed` struct in `render.rs`, `view.rs` reading `doc.parse`). A thin
  typed layer in core, such as `api::doc_parse(&mut session, path) ->
  DocParseResult`, still going through `dispatch`, would keep one
  definition of each result. Waits because the duplication is small
  so far; worth doing before the web client becomes a second client.
* **One file-access error helper.** `doc.rs`, `dir.rs` and `fs.rs` map
  `io::ErrorKind` to command errors in five places. A helper taking the
  namespace's not-found and unreadable kinds would replace them. A
  haiku-sized cleanup, for any story that next touches those files.
* **`doc.text path=<results id>`** reads from disk and answers 1001,
  while `doc.blocks path=` takes a document id (found by search 2's
  results-document, 2026-10-18). A small fix: resolve an open
  document's id before the disk.
* **`job.wait` asks less often.** Since 2026-10-19 (job-wait-status)
  a waiting `job.wait` asks `job.status` again at every `STOP_CHECK`
  slice, 50 ms, so about 20 cheap dispatches a second per waiter while
  a job runs. A separate, slower interval (half a second) for the
  re-ask, keeping 50 ms for the stop check, would do. Small.
* **Opening a large file is slow.** About 20 ms a MiB in release
  (a 2 MiB markdown file 242 ms before its first frame), measured by
  release 1's startup-budget. The goal stays "a 2 MiB file's first
  frame within three times a 100 KiB file's" (P66 in
  `docs/decisions.md`); this story makes the open cheaper and turns
  that criterion into a passing test.
* **Move to the latest stable Rust.** Asked by Andreas on 2026-10-25
  (P67). Today `rust-toolchain.toml` and `rust-version = "1.88"`;
  raise both to the current stable, fix new clippy lints, and note
  the MSRV in `docs/releasing.md`. Before publishing; a cleanup story.
* **A flaky file-finder test.** `a_refused_accept_keeps_its_message_while_the_walk_makes_no_progress`
  (`crates/codeless-tui/tests/file_finder.rs`) failed 7 of 10 runs on
  `main` pinned to one CPU (2026-10-29; once in ten whole-suite stress
  runs). Either the test's "quiet turn" misses an event the walk
  publishes between `screen` and its check, or the message is lost
  when the walk finishes: find out which, then fix the test or the
  code. A bug story.
* **The hooks' event list can drift.** `codeless_ext::hooks::PUBLISHED`
  lists the events published today by hand (ext 1 hooks); a test that
  compares it with what the code publishes would catch a new event
  that warns by mistake.
* **A flaky alternate-screen test file.** On 2026-10-30 all five
  viewer tests of `crates/codeless/tests/alternate_screen.rs` timed out
  in one `cargo xtask ci` run on first-hook-socket's branch, the screen
  showing `rows.txt` open and empty; three reruns passed. Every test
  writes the same `CARGO_TARGET_TMPDIR/alternate-screen/rows.txt`
  (`document()`), so one test's `fs::write` can truncate the file
  another is opening. A file per test fixes it. A bug story, small.
* **`view.info` without a cursor after `g / f enter`.** On 2026-10-30 `mouse_select_robust`'s property test
  (`crates/codeless-tui/tests/mouse_select_robust.rs`) failed on `main`
  and on tree-sitter-symbols' branch alike: `cursor()` in
  `tests/mouse_common/mod.rs` unwraps a `view.info` result with no
  `cursor`. proptest shrank it to `g`, `/`, `f`, `enter` (seed
  `cc 17454a25c9f16e7b75098feb4f738e96ef6b9cf45ad6a88947c12cdf50332e6f`;
  add it to the test's `.proptest-regressions` file). A `cargo
  xtask ci` run on `main` the same day saved a third case that shrinks
  to `ops = []` (seed
  `cc bfcfe95879b356837f41d41f783011cc083dddb05d4627882d62cc9413973ae6`):
  the first `cursor()` itself can fail, so it may be timing (the
  document not yet shown) rather than a key. Find which view
  `view.info` describes then, and whether the test or the command is
  wrong. A bug story.
