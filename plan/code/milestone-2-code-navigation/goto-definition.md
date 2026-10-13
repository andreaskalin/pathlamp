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

- [ ] On the fixture project of `symbol-index`, indexed, `codeless ctl
      sym.definition name=unique_fn` (one definition) returns
      `followed: true` and one candidate; the session is at its
      location, and `nav.back` returns to where it was.
- [ ] `sym.definition name=dispatch` (two definitions in different
      directories, the current document in one of them) returns both,
      the one in the current document's directory first, `followed:
      false`; the current document is now `results:sym.definition:
      dispatch` with two lines; `view.follow` on the first line jumps
      to that definition; `nav.back` twice is back at the start.
- [ ] With the cursor (`nav.update offset=`) on a call of `dispatch`
      in the open fixture, `sym.definition` with no parameters names
      `dispatch`; on whitespace it is 1002 `sym.no_identifier`;
      `name=zzz` is 1001 `sym.not_found` with `complete: true` in
      `data`.
- [ ] `codeless run sym.definition name=dispatch` in the fixture
      project with a cache returns both candidates, by path then
      position, `followed: false`, and opens nothing (no session
      document to jump in; the result is the answer).
- [ ] In a fresh headless session with no index, `sym.definition
      name=dispatch` on an open fixture answers from the open document
      with `complete: false`, and `job.list` shows a `sym.index` job
      running afterwards; after `sym.finished`, the same call has
      `complete: true` and both candidates.
- [ ] `keys.feed keys="g d"` in vi (and the emacs and less keys)
      dispatches `sym.definition`; `keys.lint` passes; the help sheet
      lists "go to definition".
- [ ] With a hand-written cache that holds a candidate outside the
      root, one beyond its file's end and one whose name has an escape
      character, `codeless run sym.definition` returns none of the
      first two, and no output or document id carries the raw
      character.
- [ ] Property test: for any set of candidates with random paths and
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
  Nothing on the screen tells the two apart but `indexing…`. For
  Andreas: follow, or list the one with a line saying the project is
  not indexed.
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
  `complete: false` adds that the project is not indexed yet; 1002
  `no identifier at the position`.
* **Not done, and why.**
  * `crates/codeless-core/tests/sym_definition.rs`,
    `a_name_with_an_escape_and_a_bidi_control_reaches_no_id_message_or_text_unsanitised`
    cannot pass: its `assert_clean` refuses every control character
    in `doc.text` of the current document, and after its first call
    that document is the two-line list of `dispatch`, whose text has
    a line feed whatever the second call does. The same test with
    line feeds allowed is in `sym_definition_names.rs` and passes.
  * `crates/codeless-keymap/tests/sym_definition_keys.rs`,
    `the_cursor_mode_has_the_same_keys_by_fall_through`, fails for
    less: its `cursor` context binds `t <char>` (till), which
    `tests/less.rs` asserts, so `t` there is a prefix. vi and emacs
    pass.
  * The vi help sheet is one row over 80x24 (19 rows in the middle
    column, 18 fit): `three_columns_of_the_vi_document_keys_are_twenty_lines`
    (21), and in `codeless-tui/tests/help.rs` the snapshot and
    `at_80x24_in_the_vi_profile_every_group_and_entry_is_on_the_first_screen`
    (`w next pane` is below the screen). Not raised. The `move` group
    has room for one row; `links` has not.
  * **The client reports the cursor's line, not its column**
    (`view::Position`, `front_end::report_view`), also in the cursor
    mode, so `g d` reads the name at the first column of the line
    unless a search has just put the session's cursor on a match. The
    story assumed tui 11 reports the column.
* **Limits.** A path with `#` cannot be a link target (`fs.resolve`
  splits there), so such an entry is listed and does not follow; the
  same holds for `search.filter_lines`. A named pipe under the root
  is refused by the regular-file check, which has no test: without
  the check the test would hang. The less profile has no key for
  `view.follow`, so its list is read, not followed. `q` on the list
  quits; back is `H` (vi), `l` (emacs).
* **Tests without a red commit**: `sym_definition_names.rs` but its
  last test (positions, a session with no document, the hostile
  name), written after the code the given tests drove.
