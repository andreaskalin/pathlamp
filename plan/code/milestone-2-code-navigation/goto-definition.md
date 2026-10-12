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
