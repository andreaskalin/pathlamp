# Enter on a hit in piped input goes to the line

As a reader of `git log | pathlamp`
I want to filter its lines, press Enter on one and be at that line
so that a results list works for standard input as for a file.

## Refinement

* **Found 2026-12-23** by the implementer of file-named-dash; older.
* The links of a results document made from standard input are `-:LINE`, and
  `nav.follow` takes them for a file's name. `search.filter_lines` on
  standard input, then `nav.follow` on a hit: 1001 `nav.no_target`, "the
  target `-:3` does not exist". With a file or directory named `-` in the
  working directory that would be opened (from reading).
* A link to `-` in a markdown document is to the file, and stays so: the
  results document's links are the generated ones.

## Acceptance criteria

- [x] `nav.follow`, a hint and Enter on a hit of `search.filter_lines` over
      standard input, open or closed since, go to that line of it, also with
      a file and with a directory named `-` beside.
- [x] Other results documents with a hit in standard input (definitions,
      references, callers, callees) do the same.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui (test). **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.

## Test writer's notes (2026-12-23)

Tests: `follow_hit_in_stdin.rs` in `crates/pathlamp-core/tests` and in
`crates/pathlamp-tui/tests`. Each case is a child process with a pipe on
standard input, beside nothing, a file and a directory named `-`.

* **Fail today:** nothing there, `nav.no_target`; a directory `-`, it is
  listed. With a file `-` the follow already reaches standard input, by
  chance: the relative target `-` exists, and `-` is then the open
  document, or is opened again.
* **Where:** `follow` in `commands/nav.rs` resolves the target `-:LINE`
  as a file. The generated link's form is free: the tests go by behaviour.
* **Which lists can hit standard input:** `search.filter_lines`;
  `sym.definition` and `sym.references`, and with the feature
  `tree-sitter` also `sym.callers` and `sym.callees` (piped source, known
  by its `#!` line, open and highlighted). The call lists are only asked
  for with the feature, which the workspace's tests have; run them with
  `--features tree-sitter` when testing the crate alone.
* **Which cannot:** `search.tree` searches files; `git.status`,
  `user.changes`, `user.send_panes`, the lists of `nav.follow` and of the
  command line name files or panes; `text.search` and `search.headings`
  make no results document.
* **Preview:** no results list has one (`dir.preview` is for directory
  documents, and the results pane has no body). Nothing to test.
* **`pathlamp run`** runs one command in a new session, so a list made
  there is never followed; `--batch` reads its requests from standard
  input. A library session without a change poster: after
  `search.filter_lines path=-` the input is read and nothing is open, and
  `nav.follow` today gives `nav.no_target`, `nav.invalid_position` (file
  `-`) or lists the directory. Sensible: go to the line when `-` is open,
  else 1001 `doc.not_open`, and never the file. Not settled, not tested.

Questions for the orchestrator:

* A link `[x](-)` in **piped** markdown goes to the start of standard
  input today, with or without a file `-`. "A link to `-` in a markdown
  document is to the file" says otherwise. Not tested either way.
* `view.yank target=link` / `sel.yank target=link` on such a hit ask
  `fs.resolve` for `-`, so they fail or take the file (from reading). Out
  of the criteria; not tested.
* `search.tree scope=visited` with a file `-` and standard input visited
  searches that file (from reading: `visited` asks `is_file` of the path
  `-`). Another story.

## Settled by the orchestrator (2026-12-23)

* No results list has a preview, so that half of the second criterion is
  dropped.
* Such a hit is gone to as `nav.goto path=- line=N` goes, also in a session
  without a change poster. It is never the file.
* A link `[x](-)` in markdown that was itself piped in goes to the start of
  standard input today, not to a file `-`. Left as it is: not a results
  document. So is `yank` with `target=link` on such a hit.

**Verified (orchestrator, 2026-12-23):** `xtask red` 2 of 2; full `xtask ci`
passed. The acceptance tests are unchanged by the implementer; the diff was
read by the orchestrator, who added a test and its fix: `doc.links
check=true` had called such a hit broken. One place decides, `hit_in_stdin`
in `nav.rs`. The contract text is in `docs/command-signatures.md`.
