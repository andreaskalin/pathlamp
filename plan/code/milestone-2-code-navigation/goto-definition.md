# Go to definition

As a reader
I want to jump to where a name under my cursor is defined
so that I can follow code the way I follow a markdown link, with one
key.

## Refinement

* **Rewritten 2026-10-12 (P50)** against the index as now planned, the
  session cursor and the `results` documents that exist.
* **`sym.definition`**, layer 2 (`docs/command-signatures.md`): takes
  `name`, or a position (`path?`, `line`, `col`), or nothing, which is
  the session cursor as the client reports it with `nav.update`
  (exact with the column cursor on, tui 11; the line's first column
  otherwise). The identifier at a position is the longest run of
  identifier characters around it (letters, digits, `_`; a run that
  is empty is 1002 `sym.no_identifier`).
* **Candidates** are the definitions of the name from the session's
  index and the open documents' symbols (`sym.search match=exact`),
  ranked: same file as the position first, then same directory, then
  everything else; within a rank by path, then position. Without a
  position (a bare `name` in `codeless run`), the first two ranks are
  empty. The result carries `name`, `candidates[]` (ranked `Symbol`s)
  and `followed`.
* **One candidate is followed at once**: a jump as `nav.follow` makes,
  so `nav.back` returns; `followed: true`. **Several** open a
  `results` document of them as the current document, a jump, made as
  `search.filter_lines` makes its (`commands/search.rs`,
  `results_document`, `jump_derived`): id `results:sym.definition:
  <name>`, one `line` block per candidate reading `path:line: ` and
  the line's text, with a link to the location, in rank order; `enter`
  (`view.follow`) on one follows it, and `nav.back` from there returns
  to the list, then to where the reader was. `followed: false`. This
  is nav 4's rule for a bare file name with several matches: a list,
  not a guess.
* **No index yet**: the first `sym.definition` (or `sym.references`)
  of a session with no index built or running starts `sym.index` for
  the project root of the position's file (or the current document's)
  and answers from what it has, `complete: false` in the result; the
  job's `sym.finished` is the signal to ask again. Nothing is indexed
  before a reader asks for a symbol.
* A name with no definition anywhere is 1001 `sym.not_found`, with
  `complete` in `data` so a script can tell "not yet" from "not at
  all".
* **Keys** (proposed, P50; `docs/decisions.md`): vi `g d`; emacs `D`,
  alias `alt-.`; less `t`, less's own "next tag" key, unbound until
  now (`profiles/less.toml` says so in its header: update it). All in
  the `document` context, so they work in the cursor mode by
  fall-through, where the position is exact. `labels.toml`:
  `"sym.definition" = ["links", "go to definition"]`. The keymap lint
  must pass.
* The status line shows `indexing…` while a `sym.index` job runs
  (client state from `sym.progressed`/`sym.finished`), and the
  message line shows 1001 and 1002 as it shows other errors.
* Out of scope: identifiers in code as links (backlog), import
  resolution, a picker widget, `sym.references` (next story).

## Adjusted 2026-10-13

Against symbol-index as built (orchestrator):

* **Candidates come through what `sym.search` uses**, with its root
  rule: the session's index is asked only when it is of the project
  of the position's file (or of the current document); otherwise only
  the open documents answer, `complete: false`, and the `sym.index`
  this command starts is for that project's root, replacing the other
  index. `Index::lookup(name, role, match)` is an iterator; ranking
  takes all exact matches of one name, which is small.
* **A served session never reads the cache on the main thread**
  (symbol-index, "As built"); the job this command starts reads it,
  so in a project indexed before, the second answer comes in well
  under a second. `codeless run` reads the cache itself.
* **What comes from the cache is not trusted**: it is a file the user
  can write. A candidate whose path is not under the index's root, or
  whose file cannot be read, or whose position lies beyond the file,
  is left out of the candidates and of the `results` document; the
  line's text is read from the file and goes through the document
  pipeline, so it is sanitised as any content is; a name with a
  control or bidi character is never put in a document id or a
  message unsanitised (tests with a hand-written cache).
* The error kinds 1001 `sym.root_not_found` and the others of
  `sym.index` can come back from the job this command starts; the
  command itself still answers from what it has.

## Acceptance criteria

- [x] On the fixture project of `symbol-index`, indexed, `codeless ctl
      sym.definition name=unique_fn` (one definition) returns
      `followed: true` and one candidate; the session is at its
      location, and `nav.back` returns to where it was.
- [x] `sym.definition name=dispatch` (two definitions in different
      directories, the current document in one of them) returns both,
      the one in the current document's directory first, `followed:
      false`; the current document is now `results:sym.definition:
      dispatch` with two lines; `view.follow` on the first line jumps
      to that definition; `nav.back` twice is back at the start.
- [x] With the cursor (`nav.update offset=`) on a call of `dispatch`
      in the open fixture, `sym.definition` with no parameters names
      `dispatch`; on whitespace it is 1002 `sym.no_identifier`;
      `name=zzz` is 1001 `sym.not_found` with `complete: true` in
      `data`.
- [x] `codeless run sym.definition name=dispatch` in the fixture
      project with a cache returns both candidates, by path then
      position, `followed: false`, and opens nothing (no session
      document to jump in; the result is the answer).
- [x] In a fresh headless session with no index, `sym.definition
      name=dispatch` on an open fixture answers from the open document
      with `complete: false`, and `job.list` shows a `sym.index` job
      running afterwards; after `sym.finished`, the same call has
      `complete: true` and both candidates.
- [x] `keys.feed keys="g d"` in vi (and the emacs and less keys)
      dispatches `sym.definition`; `keys.lint` passes; the help sheet
      lists "go to definition".
- [x] With a hand-written cache that holds a candidate outside the
      root, one beyond its file's end and one whose name has an escape
      character, `codeless run sym.definition` returns none of the
      first two, and no output or document id carries the raw
      character.
- [x] Property test: for any set of candidates with random paths and
      positions and any current file, the ranking puts every
      same-file candidate before every same-directory one, those
      before the rest, and is a total order (sorting twice gives the
      same list).

## Execution notes

* **Crates:** codeless-core (`commands/sym.rs`), codeless-index
  (ranking), codeless-keymap (`profiles/*.toml`, `labels.toml`),
  codeless-tui (the status line's `indexing…`).
* **Commands:** sym.definition (new); sym.index (started by it when
  none exists).
* **Depends on:** symbol-index.
* **Model:** sonnet.

## As built (2026-10-13)

* Built: `codeless_index::rank`; `sym.definition` in
  `crates/codeless-core/src/commands/sym.rs`, with `named` (the name a
  command is asked about: `name`, or the identifier at a position or
  at the session cursor, with the file the reader is in and its
  project root) and `identifier_at`, which `sym.references` takes as
  they are; `Indexing::job_of`; `Entry`, `flat` and a `results_document`
  that takes an id and entries in `commands/search.rs`, which
  `search.filter_lines` now calls too; the keys and the label; the
  client's `crates/codeless-tui/src/indexing.rs` and the word in the
  status line. No new dependency.
* **The result** is `name`, `candidates` (`Symbol`s, ranked),
  `followed` and `complete`. Candidates come through what `sym.search`
  uses (`definitions`, which both call): the open documents'
  extracted symbols, and the index when it is of the root asked about.
  The root is the project of the position's file (`path`), else of
  the current document, else of the working directory.
* **One candidate is followed also when the answer is not complete**:
  before the index is there, a name the open document defines once is
  jumped to at once, though the project may define it elsewhere too.
  Seen in the walk: `g d` on `parse` in `doc.rs` jumped to the
  file's own `parse`; the same key after indexing listed twelve.
  Ruled: it is followed, and the client says so (below).
* **With no document open nothing is opened** and `followed` is
  false, with one candidate as with several: the result is the
  answer. That is `codeless run`, and a served session before its
  first document.
* **The index job** is started through `sym.index`'s own `start_index`
  when the session has no index of the root, in a session with a main
  loop (`Jobs::has_loop`), unless the last job started indexes that
  root and still runs: a second `g d` does not cancel the first job.
  Under `codeless run` nothing is started (the process ends with the
  command); with no cache the answer is `complete: false`.
* **What is not trusted.** Each candidate is checked against its
  file before it is offered (`checked`): the text is the open
  document's, else the file's, read with the decoding the index uses;
  the candidate is kept when the text has its offset, on a character
  boundary, and that offset is the line and column the index gives
  (`TextStore::offset_to_pos`, the only use of the three numbers:
  nothing is sliced by them). A file is read only when its path,
  **canonicalised, with every symbolic link and `..` followed**, is
  under the canonical root and is a regular file: a link out of the
  project is left out, a link within it is kept under the name the
  index has. An open document is the reader's own and is not
  compared with the root. The name is replaced by `flat(name)`
  (control characters to U+FFFD, then `codeless_text::sanitise`) in
  `name`, in every candidate, in the document id, in the message and
  in `data`; the line of the `results` document, path included, goes
  through the same. Paths in `candidates` are as the index has them,
  as every command returns paths.
* **The bound**: the files of the first 200 candidates in rank order
  are read (`READ_AT_MOST`), each file once, on the main thread.
  Beyond 200 the candidates are not returned; the `results` document
  ends with a line `not listed: N more`, which is no link, and one
  valid candidate of more than 200 is listed, not followed. A file is
  read whole: a candidate in a very large file costs its read, as
  following it would.
* **The `results` document**: `<path relative to the root>:<line>: `
  and the line, trimmed; the link is `<path>:<line>:<col>`, with `%`
  written `%25`, since `nav.follow` decodes a target.
* **`indexing…`** is client state from `sym.progressed` and
  `sym.finished` (a set of job ids), `indexing...` with ASCII glyphs,
  between the mode's word and the mouse state. **Nothing on the bus
  says a job started**, and progress comes every fifty files: a
  project of fewer files never shows the word. A thread posts the
  loop an event per `sym.progressed`, as `tokens::listen` does.
* **Messages**: 1001 reads ``no definition of `x` ``, and with
  `complete: false` ``no definition of `x` yet: the project is not
  indexed``; 1002 `no identifier at the position`.
* **Tests without a red commit**: `sym_definition_names.rs` but its
  last test (positions, a session with no document, the hostile
  name), written after the code the given tests drove.

### After the orchestrator's rulings (2026-10-13)

* **The hostile-name test** allowed no line feed in `doc.text`, which
  a list of two lines has: corrected to allow line feeds there and
  nothing else anywhere (a given test, by ruling).
* **less** (Andreas, 2026-10-13, replacing an earlier ruling): the
  less profile's `cursor` context has no till motions. `t <char>` and
  `T <char>` are gone from it, so `t` there falls through to the
  document's `t`, go to definition, where the cursor is exactly on a
  name; till is `f <char>` then `h`. `T` in less's cursor mode is
  what the document gives it: nothing, until `sym.references`. vi and
  emacs keep till. The given test stands as written (changed under
  the first ruling, then reverted); `crates/codeless-keymap/tests/less.rs`
  and `crates/codeless-tui/tests/cursor_mode_keys.rs` say the new
  rule. The labels `till char` and `till char back` stay: vi and
  emacs bind them, and the lint passes.
* **The vi key sheet is one row longer than 80x24** (provisional
  ruling, for Andreas). The middle column holds Search (5 rows),
  Links & history (a title row and 7) and Panes (a title row and 5):
  19 rows where 18 fit under the title line, a blank row, the header
  and the divider. `help.open columns=3` is 21 table lines (was 20);
  at 80x24 exactly one entry, `w` next pane, is below the first
  screen, and at 80x25 none is. No layout code and no constant was
  changed: three tests say the new numbers. The label stays in
  `links`. **`sym.references` adds another row to the same column**,
  so two entries will be below the screen at 80x24 unless a row
  goes.
* **The column cursor is the session's cursor.** With the column
  cursor on, the client reports `nav.update offset=` with the source
  offset of the character it stands on (`view::Position`, sent by
  `front_end::report_view` whenever it differs from what was last
  told); with it off it reports `line=` as before. `nav.update`
  took `offset` already: no contract change. So `v`, `w` onto a
  call, `g d` reads that name. What else reads the session's cursor
  while the column cursor is on:
  * `search.start`, `search.next`, `search.prev` start at the
    cursor's character, not at the start of its line: a match
    earlier on the line is no longer the first one found forward.
  * a location left by a jump, a mark (`mark.set`) and `nav.history`
    record the column; going back still shows the line, and a jump
    leaves the cursor mode as before, so the column cursor is not
    put back.
  * `session.info` gives the column.
  * breadcrumbs (the heading above the offset), `dir.*` (the line)
    and `sel.yank target=location` (`path:line`) are unchanged.
  Nothing changes with the column cursor off.
* **A single candidate is followed also while the answer is not
  complete** (the story's rule). The client then says `not indexed
  yet: there may be more definitions` in the status line, from the
  result's `followed` and `complete`, as it makes the messages of
  `config.toggle` and `sel.yank` from their results
  (`front_end::keys_ran`). A script has `complete`.
* **1002 with the column cursor off** reads `no identifier at the
  line's start: use the cursor mode`. The command cannot know that a
  position came from a report of a line only, so the client says it:
  `keys_ran` replaces the message of `sym.no_identifier` while the
  cursor mode is off. Through `ctl` the command's own message comes
  back.
* **Limits.**
  * A path with `#` cannot be a link target (`fs.resolve` splits
    there), so such an entry is listed and does not follow; the same
    holds for `search.filter_lines`.
  * The less profile has no key for `view.follow`, so its list is
    read, not followed.
  * A candidate's file is read whole on the main thread, 200
    candidates at most: a very large file costs its read.
  * Paths in `candidates` are as the index has them, not sanitised,
    as every command returns paths; the `results` document's lines
    are.
  * A named pipe under the root is refused by the regular-file
    check, which has no test: without the check the test would hang.
  * A project of fewer than fifty files never shows `indexing…`.
  * `q` on the list quits; back is `H` (vi), `l` (emacs).
  * `enter` follows the focused link (`tab`), not the cursor line.
* **Verified by the orchestrator** (2026-10-13): red check 7 of 7,
  `cargo xtask ci`, the tui property files `cursor_mode`,
  `column_cursor`, `column_motions` and `selection` at 3 000 cases,
  stress 10 of 10, and a walk in `tmux` with the branch's release
  build (vi: `v`, `w` onto `asked`, `g d` says not indexed yet, again
  after a few seconds lists two definitions, `tab` `enter` follows,
  `H` twice returns; less: `esc v`, `w`, `t` the same list).
  **Mutants on the diff were not finished**: 87 found, 6 tested when
  the session ended (5 caught, 1 missed: `Indexing::job_of` replaced
  by `Some(1)`, `crates/codeless-core/src/index.rs`). Run in full on
  2026-10-14: 87 mutants, 73 caught, 10 unviable, 3 timeouts
  (`ensure_index` made a no-op or its conditions inverted: the tests
  wait for an index that never comes), 1 missed, the one above; a
  unit test in `crates/codeless-core/src/index.rs` now catches it.

