# Standard input is not mistaken for a file named -

As a reader in a directory that has a file or directory named `-`
I want `-` to mean standard input in every command
so that they agree.

## Refinement

* **Found 2026-12-23** by the review of stdin-read-on-loop; older.
* `resolve_lenient` turns `-` into `<cwd>/-` when that exists. With standard
  input open, `doc.info path=-` and `doc.close path=-` say `<cwd>/-` is not
  open, and `sym.definition` at a position reads the file (or gives 1003 "Is
  a directory").
* With a directory `-`, `mark.jump` to closed standard input opens an empty
  listing under the path `-`, which `doc.open -` then shows until more
  arrives.
* The file itself is named `./-`, as for other programs.

## Acceptance criteria

- [x] With a file, and with a directory, named `-` in the working
      directory: `doc.info`, `doc.close`, `sym.definition` at a position
      and `mark.jump` mean standard input by `-`, as without it.
- [x] `./-` opens the file or the directory.

## Execution notes

* **Crates:** pathlamp-core; black-box test in pathlamp (its own working
  directory). **Split roles** (P100).
* **Points:** 3 (2 before the command line and the two commands below). **Model:** sonnet.

## Test writer's notes (2026-12-23)

Tests: `crates/pathlamp/tests/stdin_named_dash.rs`.

* **Fail today:** `doc.info`, `doc.close`; `sym.definition`,
  `sym.references`, `sym.callers`, `sym.callees` at a position (also in
  `pathlamp run`); `mark.jump` to closed `-` with a directory.
* **Also fails, wider than the story:** once `./-` is open, `doc.info`,
  `doc.close`, `doc.text`, `doc.blocks` and `doc.outline` (`-` not open)
  give or close that document by `-`: they look it up under the resolved
  name before they look at `-`.
* **Outside pathlamp-core:** with a directory `-`, `pathlamp -`,
  `pathlamp render -` and no FILE at all, output piped on, print its
  listing (`render_file` in `crates/pathlamp/src/render.rs` asks
  `is_dir`).
* **Already right (guards):** `doc.reload`, `doc.parse`, `doc.text`,
  `doc.blocks`, `doc.links`, `doc.outline`, `sym.outline`, `text.search`,
  `mark.set`, `doc.open`, `nav.goto`, and `mark.jump` with a file `-`.
* **Links:** `./-` and `-` in a markdown document both lead to the file or
  directory, which is right for a link; guarded.
* **`nav.goto ./-` cannot open a directory:** `nav.goto` refuses every
  directory with 1003 `doc.unreadable`. The guard asks for that.
* **`pathlamp serve` takes no FILE**, so `./-` on a command line is tested
  with `run`, `render` and the viewer's piped form.
* **Not tested, take no standard input but read a file `-` as `-`:**
  `search.filter_lines` (1001 without the file, filters it with it) and
  `bookmark.set` (bookmarks it). `user.open_with` hands `-` on as typed;
  `git.blame` and `git.diff` refuse it. A decision for the orchestrator.

**Orchestrator, 2026-12-23, on the writer's questions:**

* The command line (`pathlamp -`, `pathlamp render -`, piped input) is in the
  story: `crates/pathlamp` is touched too. So is `./-` open beside `-`.
* `nav.goto` refuses every directory, `./-` too: right as it is.
* `search.filter_lines` takes `-` as the open document of standard input;
  not open, it is 1001 `doc.not_open`, as for the other readers.
  `bookmark.set` refuses `-` with 1003 `doc.not_a_file`: standard input
  cannot be opened by a later session. The implementer writes both tests.
* A link to `-` or `./-` in a document leads to the file, as today.
  `user.open_with` is left as it is.

## As built (2026-12-23)

* **The decision is in `resolve`** (`commands/doc.rs`): `-` resolves to
  `-`. `resolve_lenient` (`doc.info`, `doc.close`, the open document a
  reader or a symbol command looks up) follows from that.
* **Apart from it**, because they ask whether a name is a directory:
  `mark.jump` and `render_file` (`crates/pathlamp/src/render.rs`).
* `search.filter_lines` reads `-` as the other readers do: the open
  document, 1001 `doc.not_open` in a streaming session that has none,
  its input in `pathlamp run`.
* `bookmark.set path=-` is 1003 `doc.not_a_file`.
* Own tests: `crates/pathlamp-core/tests/stdin_by_dash.rs`.
* **Left, older:** the links of a results document made from standard
  input are `-:LINE`, which `nav.follow` takes as a file's name: with
  nothing called `-` it is `nav.no_target`, with a directory it opens
  that.

**Verified (orchestrator, 2026-12-23):** `xtask red` 6 of 6; full `xtask ci`
together with align-older-losses passed. The diff was read by the
orchestrator. The contract text is in `docs/command-signatures.md`.
