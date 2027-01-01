# Backlog

Ideas that are part of the vision but not scheduled. An idea moves into
a track when it earns a milestone. Each entry says why it waits.

## Bugs to triage

Bugs that are not serious (`CLAUDE.md`, "Principles"; P147), newest first.
Each says what happens, how to see it, and where it was found. Andreas
chooses which become stories.

Those found before 2026-12-31 are stories in release 6 and term 7.

* **On Linux a viewer that was sent to the background cannot be ended with `kill %1`.** To see it in bash: Ctrl-Z, `bg`,
  `kill %1`: `jobs` says "Stopped (tty output)" for good; `fg` or `kill -9 %1` helps. So 15 times of 15, also with
  `kill -CONT %1` for `bg`; on macOS it ends, 30 of 30, and without `bg` it ends on both. The cause: after every continue
  pathlamp takes the terminal (`resume` in `crates/pathlamp-term/src/suspend.rs`), and from the background that stops it
  (`SIGTTOU`). When `kill` continues it, Linux begins the same call again, which stops it before the thread that ends it has
  run. Proposed: a viewer that is continued in the background leaves the terminal alone and sends its group `SIGTTOU`
  itself, so that it stops in no call, and looks for a signal to end before anything else once it is continued. Found
  2027-01-01 while looking for why a test failed on the Macs; not new. Another cause than in continued-without-a-stop.
* **In rxvt the key after Shift-Delete and the like is lost.** rxvt sends `ESC [ 3 $` for Shift-Delete, and the same form for
  the other keys with a number (Insert, Home, End, the pages) with Shift. `$` does not end a sequence by the standard, so the
  decoder (`crates/pathlamp-term/src/input/decode.rs`, `csi`) waits for more, drops it after the timeout, and drops the next
  key too if it can be a final byte, as `j` can. To see it: urxvt, Shift-Delete, `j`, `j`: one line down and not two. Seen with
  the bytes, not in urxvt itself. Found 2027-01-01 by the review of mutants-gaps-in-term; not new.
* **The rest of an enormous escape sequence from the terminal is taken for keys.** `crates/pathlamp-term/src/input/decode.rs`
  promises that nothing that starts as an escape sequence is ever typed, but what comes after its limits is. Two cases:
  `ESC [`, 303 times `1` and `A` gives 49 keys `1` and an `A` (the limit is 256 bytes); `ESC ] 0`, 65,536 times `x`, then `q`
  and BEL gives `q`, which quits, and Ctrl-G (the limit is 64 KiB, and has to be: an unended string would otherwise swallow
  every key). No terminal known to us sends either, and a viewed file cannot bring it about, since its content is sanitised.
  Found 2027-01-01 by the work on mutants-gaps-in-term; not new.
* **On Windows the watch may look through a link put in a deleted directory's place.** When a watched directory is
  deleted, the crate notify (8.2.2, `src/windows.rs`, `handle_event`) asks by its path whether it still exists. A link to
  another server that stands there at that moment would be followed. It needs somebody who can replace directories on the
  reader's disk; `docs/configuration.md` says that a directory replaced while it is open is not covered in every case.
  Found 2027-01-01 by reading, not tried on Windows; in 0.2.4 too. Andreas chose triage the same day.
* **A UTF-16 file is shown with `^@` between the characters.** Seen on an `.ini` file in `C:\Users\All Users`.
  `docs/configuration.md` says that UTF-16 is not read, so this is a known limit, but the reader is not told why the text
  looks so. Found 2027-01-01 by Andreas on Windows; older.
* **An `.aspx` file has no syntax highlighting.** Found 2027-01-01 by Andreas on Windows, who says it is not a priority;
  older.
* **Enter on a `.lnk` file in a listing shows nothing on Windows.** Not reproduced: on Linux a made-up `.lnk` is said to
  be binary, as a `.docx` is. Found 2027-01-01 by Andreas on Windows.
* **A key can wait 0.2 to 0.4 s when very large diagrams arrive.** Eight sequence diagrams of 50 participants and 900 messages:
  each time some of them come or go, the one on the screen is laid out whole, 2,710 rows, and probably twice (not traced; that
  may be a cheap gain). The full cure is to lay out only the part that is shown. Ordinary diagrams take under 10 ms. Found
  2026-12-31 by the review of diagrams-take-little-memory; new in 0.3, as diagrams are.
* **Scripts that wait for a slow diagram keep others from being drawn.** Five `doc.draw` commands that wait for the same
  slow diagram take all four places for drawing, and no other diagram on the screen is begun until it is done. Found
  2026-12-31 by the review of diagrams-take-little-memory; older in part, by reading; new in 0.3, as diagrams are.
* **A diagram whose drawing was cancelled is called wrong.** When the viewer's own job is ended with `job.cancel`, the next
  `doc.draw` at that width answers `invalid` of a diagram that is right, and the viewer shows its source at that width from
  then on. Found by the same review; older than it, by reading.
* **Following a file of very long lines that is written often still fills the memory.** 200 lines of `.rs` of 19.9 kB each
  (3.9 MB), 60 appends 200 ms apart, end the viewer under a limit of 4 GB; as `.txt` it stays at 53 MB. A cancelled
  highlighting job looks at its flag every 500 lines, however long they are; pieces with a limit in bytes would mend it.
  Lines over 20,000 bytes are not highlighted. Found 2026-12-31 by the review of highlighting-stops-when-cancelled;
  older.
* **The cursor is not marked after a search that is given up, on a diagram shown as written.** A mermaid diagram and a
  paragraph, height 10: cursor mode on, search for `a` and accept, `=`, then type `ash` in a search and press esc. The
  first cell was marked before the search and is not after it; the reported place is the same. Seen by a random test,
  which can fail so in any run: `crates/pathlamp-tui/tests/drawn_search_property.rs` ("given up"), seed
  `b0e8f227c7b1e63a756e7df832732523adff1682b8a1d258ab9b35a1d72e8c44`. Found 2026-12-31 by rows-share-their-prefixes,
  and older than it; new in 0.3, as diagrams are.
* **A key sequence of the reader's own does nothing in a prompt or among the hints.** With `"g b"` under `[keys.prompt]`,
  `: g b` types `b`: the contexts of the prompt, the hints and a question are taken off and put back after every key, and
  the keys typed so far go with them (`crates/pathlamp-tui/src/front_end.rs`). Single keys work. By reading and in test
  programs; older. Found 2026-12-31 by moving-on-ends-the-choice-of-a-link.
* **`S` sends though the key file has a sequence `S a`, when that was not loaded.** A row with an unknown command is
  skipped, and a file that does not parse gives no keys at all; pathlamp says so, but `S` is then the shipped key and
  sends the selection to the paired pane. To see it: `"S a" = "no.such"`, a selection, a paired pane, `S`. Suggested: a
  skipped row still holds its first key, and a reload that does not parse keeps the keys from before. Found 2026-12-31 by
  the review of own-sequence-before-a-shipped-key.
* **In rendered markdown an empty line at an end of a mouse selection is copied but not marked.** `# T`, an empty line,
  `para one`: a drag from the empty row to the paragraph copies `"\npara one"`. The cursor mode marks it. Older; found
  2026-12-31 by the review of empty-entry-seen-in-a-selection (`empty_line` in `crates/pathlamp-tui/src/column.rs`).
* **A reload that puts markup where the cursor's character was leaves the cursor and the session a character apart.** In
  `a.md` with `p0\n\nsee xx here\n`, turn the cursor mode on, go to the first `x`, and write `see **xx** here` in the
  file: the cursor shows the space before, the session the first `*`. Found 2026-12-31 by heading-letter-over-reload.
* **`t` in a directory outside a repository makes an index of another directory:** of the one pathlamp was started in, not
  of the one shown. Seen in a test program, not tried in the viewer. Found 2026-12-31 by the review of the chosen link.
* **A blank line has two line numbers in a markdown file that draws nothing.** In `doc.md` with `\n\n[l]: x.md\n\n` (a link
  definition and blank lines alone), from line 3: a typed line number of a blank line leaves the session on line 3, and a
  jump there on line 1. Only a script sees it. Found by a random test on GitHub,
  `a_blank_line_has_one_row_however_it_is_gone_to` in `crates/pathlamp-tui/tests/blank_line_typed.rs`; the test leaves
  such files out until then (`draws`).
* **Each highlighting job fills caches that are not freed.** The regular expressions of the highlighter keep a set of
  caches for each thread, up to some nine, and each job is a thread of its own. A 4 kB `.rs` file that is written 50
  times takes the viewer from 41 to 103 MB, where it stays. One long-lived thread for these jobs kept it at 43 MB in a
  trial; the price is that one document's colours wait for another's. Found 2026-12-31 by the search for the memory of
  a followed file; the same in 0.2.2.
* **The event `sym.upgraded` copies the whole outline.** With 30,000 functions in a file that is some 630 MB for a
  moment, and keys wait 0.4 to 0.7 s; nothing to notice in ordinary files. The viewer gets the event and does not use it.
  Found as the one above; the same in 0.2.2.
* **A file written again with the same text moves the reader to line 1.** With `user.follow` on, `touch` a file that is
  open, or write the same bytes again: the reader is moved to line 1 though no line differs. `docs/command-signatures.md`
  does not say what a reload without a changed line gives, and a test pins line 1. Recommended: the reader stays.
  Found 2026-12-31 by the review of follow-moves-to-the-second-write; older.
* **A file removed and written anew moves the reader to line 1.** With `user.follow` on, remove an open file and write
  it again 0.1 to 0.7 s later: in 11 of 20 tries the reader ended at line 1 and not at the change. The change is told
  before the new text is read. Found as the one above; older.
* **An entry of `git.status` can open the file of another directory.** In a directory whose name is not UTF-8, with a
  twin beside it that has U+FFFD in its name, following an entry opens the twin's file: the entries have their paths as
  text. Found 2026-12-31 by the review of git-in-a-name-not-utf8; older.
* **A file renamed from a name that is not UTF-8 has the diff of a new file.** Found as the one above; older.
* **An HTML comment with blank lines in a quote shows `>` marks.** The marks of its later lines are shown as text, as in
  `│   >   -->`. Found 2026-12-31 by the tests of rows-share-their-prefixes; older.
* **A batch that is ended by a signal can still start a request.** SIGTERM during a `job.wait` in an array: the
  requests after it in that array are begun. Seen only with a debug delay of 3 s. Found 2026-12-31 by the review of
  batch-waits-for-a-job; older.
* **`cargo xtask docs` and `cargo xtask smoke` run pathlamp with the developer's own HOME**, so they may write to its
  history. Found 2026-12-31 by the work on scripts-keep-to-themselves; older.

## Content

Mermaid as text, mathematics and images are planned for 0.4: markdown 6.

* **Mermaid diagrams as pictures** where the terminal can (wanted by Andreas
  in the end, 2026-10-27; saved for later 2026-12-28, P127). Waits because the
  text drawing serves, and it costs some 13 points, a font and some 5 MB. What
  is known (`docs/research/diagrams-maths-images.md`, and a reading of the code 2026-12-28):
  * `mermaid-svg` 0.8 makes the SVG, `resvg` with its text feature the bitmap.
    Labels need a bundled sans-serif font (OFL-1.1, about 0.4 MB; its licence
    is met as in P120). `merman` is the alternative: it has limits, but adds 14
    to 26 MB.
  * **The renderer has no limits**: 71 bytes of gantt chart became 463 MB of
    SVG. So pathlamp starts itself in a hidden mode as a child, which is killed
    after 2 seconds and has 512 MB of memory at most on a Unix; source over
    50 kB and SVG over 8 MB are refused. pathlamp-platform can start, feed,
    time and kill a child, but cannot limit its memory, and on Windows a
    child does not end with pathlamp.
  * It falls back from picture to text drawing to source, also for a character
    the font lacks. An option `draw.mermaid` (`auto`, `text`, `source`), the
    theme by the background, and `doc.draw as=svg`, which says
    `unsupported` for a diagram until then.
  * Three stories: the child with limits and the hidden mode (4), SVG to a
    bitmap with the font (4), the store, the fallback and the option (5).
  * To be tested: a gantt task of 999 999 999 days, 2 000 nodes and 5 000
    nested groups show text or source within 3 seconds, leave no child and do
    not grow the viewer by more than 50 MB; an SVG that names a file or an
    address opens nothing; quitting ends the child; `text` starts none.

* **Notebooks** (`.ipynb`) and **manual pages** as document kinds.
* **Reading width**: an option such as `view.max_width` that caps the
  width paragraphs are laid out to (left-aligned or centred), so a
  200-column terminal stays comfortable to read. Wanted by Andreas
  (2026-10-05), not urgent; it is a `LayoutOptions` field like
  `join_lines` (tui 8).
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
  that owns its own buffer; pathlamp itself stays read-only.
* **Small edits in place** (tick a task list item, fix a typo). Waits
  because it is the first step to becoming a worse Helix. If it is ever
  done, it is a user command that rewrites the file and lets pathlamp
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
  if pathlamp loads syntaxes at run time); the rule file alone covers
  every syntax two-face bundles (code 2, user-rules).
* **Ink scripts** (`.ink`, inkle's language for interactive stories).
  Wanted by Andreas (2026-12-23), not urgent. Today the ending is
  unknown, so a script has no colours and no outline. Wanted: colours for
  comments, tags (`# ...`), logic (`~ ...`, `{...}`), choices (`*`, `+`)
  and diverts (`-> name`); an outline of knots (`=== name ===`), stitches
  (`= name`) and functions; `g d` on a divert's target; perhaps `INCLUDE
  file` as a link. The outline is a rule file; the colours need a syntax:
  check whether two-face has one, otherwise one of our own (the entry
  above). After "One language and extension table", below.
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
* (The interactive viewer on Windows is planned: term milestone 5, P113.)
* **GNU screen.** Its behaviour is unverified in the research.
* **A theme of one's own.** A colleague of Andreas's asked (2026-10-19)
  for other colour palettes. `pathlamp-theme` already parses a theme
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

* **The column of `FILE:LINE:COL`**: the command line parses the
  column (`crates/pathlamp/src/opening.rs`, `Target::Line { col }`)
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

* **Copying a mouse selection with the terminal's copy key.** Andreas
  (2026-10-17) wants pathlamp to keep the mouse, and might later want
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
  2026-11-04: Andreas reads with pathlamp only now (markless dropped)
  and often presses the wrong copy key between kitty (`ctrl+shift+c`),
  Chrome (`ctrl+c`, where `ctrl+shift+c` opens the developer tools),
  pathlamp (`y`) and terminals with `ctrl-ins`. "It may not hurt to
  support `ctrl+shift+c`": more aliases of `sel.yank` later.
* **Search history across sessions**, as less keeps it in
  `~/.lesshst` (Andreas, 2026-10-28). The `/` and `?` prompt's history
  ring (`crates/pathlamp-tui/src/prompt.rs`, tui 4) lives in memory
  for the session, and it is gone when pathlamp quits. Project search
  already keeps its queries on disk (`search.history`, search 2), in
  the state directory, per project. To decide: per project or one
  file for all, as less does; which prompt kinds are kept (search,
  filter, go-to); and the cap. Related to "Resume where I was" above.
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

* **Typed command facade.** The TUI and `pathlamp render` call commands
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
* **`job.wait` asks less often.** Since 2026-10-19 (job-wait-status)
  a waiting `job.wait` asks `job.status` again at every `STOP_CHECK`
  slice, 50 ms, so about 20 cheap dispatches a second per waiter while
  a job runs. A separate, slower interval (half a second) for the
  re-ask, keeping 50 ms for the stop check, would do. Small.
* **Move to the latest stable Rust.** Asked by Andreas on 2026-10-25
  (P67). Today `rust-toolchain.toml` and `rust-version = "1.88"`;
  raise both to the current stable, fix new clippy lints, and note
  the MSRV in `docs/releasing.md`. Before publishing; a cleanup story.
* **Measured performance items** (refactoring review, 2026-12-05):
  `nav.follow` parses and weaves the document twice when it has
  implicit symbol links; `link_code` searches linearly; layout's
  `assemble` scans earlier tables per block; the keymap lint builds a
  trie per candidate; the built-in themes are parsed on every call.
  Measure first; a story for each that shows.
* **The hooks' event list can drift.** `pathlamp_ext::hooks::PUBLISHED`
  lists the events published today by hand (ext 1 hooks); a test that
  compares it with what the code publishes would catch a new event
  that warns by mistake.
* **Copy the status line's message.** From ext 1's demo (2026-10-31,
  Andreas: backlog, not a priority): the message (a user command's
  output, `g i`) cannot be selected with the mouse, and `M` (mouse off,
  to let the terminal select) clears it. Ideas: `M` keeps the message;
  `y` with no selection copies it.
* **A list picker** (`prompt.open kind=choose`). Promised by ext 3's
  question 2 (P82): send-ui uses the command prompt for now.
* **Generating a `tags` file with Universal Ctags.** Promised by code
  3's question 6 (P82): code 3 reads a `tags` file, it does not make
  one.
* **A blame document that grows as blocks arrive.** Promised by git
  1's question 5 (P82): the blame document is made from the whole
  output first.
* **Offer several matches in the finder.** When a bare file name in a
  document matches several files (nav 4's implicit links) or
  `sym.definition` finds several candidates (code 2), a results
  document opens today, since no picker existed then ("No picker
  widget"). The file finder (search 3, tui 7, `g f`) is one now: open
  it filled with only the matches, fuzzy filter and Enter as usual.
  `sym.references` and search results stay lists. For Andreas to
  decide (2026-10-31).
* **vim's sideways scroll keys in the vi profile.** `zh`/`zl` (a
  column) and `zH`/`zL` (half a screen) for `view.hscroll`, as vim
  has them; today `,` `.` and shift-left/right scroll sideways in
  every profile. Andreas (2026-11-04): not now; only if someone else
  asks for it.
* **Include and exclude globs for a tree search.** Andreas
  (2026-11-15): his grep habit is `--include=*.cs --include=*.sql
  --exclude-dir=bin --exclude-dir=obj --exclude-dir=.worktrees`, and in
  one project `--exclude-dir=deploy2`. Covered without new code:
  `scope=types types=cs,sql` for the includes; `.gitignore`, or a
  `.ignore` file kept out of git with `.git/info/exclude`, for the
  excludes; a PR's worktree is searched by opening pathlamp in it; an
  ignored folder by `search.tree path=… ignore=false`, and by a key
  bound to a preset project prompt (release 2 project-prompt-presets).
  Filter words in the
  prompt line (`in:`, `type:`) were dropped: a literal search for them
  would break. Release 2 search-reading-place adds the ignored folder
  being read. Reopen only if these prove too blunt.
* **User commands that run pathlamp's own commands.** Claude's idea
  (2026-11-15): it first offered this as working today, which it is
  not; Andreas: "might be nice, but not now". A `[commands.<name>]` entry can only run an
  external program; it might also name pathlamp commands with preset
  parameters (an alias, or a short sequence), so that a search scope or
  a common view setting is one short command on the `:` line as well as
  a key. Today a key binding does that for one command, and release 2
  project-prompt-presets covers the project search.
* **A paragraph of hundreds of kilobytes is laid out whole** (measured 2026-12-28 for
  long-paragraph-few-layouts). One layout of 200 KB takes some 20 to 50 ms and of 1 MB some 200 to 400 ms,
  in one turn: when it is opened, resized, or a formula in it is opened by a search. To lay out only the rows near the
  screen the height pass would have to know where the lines of a paragraph break without laying it out. Waits because such paragraphs are rare.
