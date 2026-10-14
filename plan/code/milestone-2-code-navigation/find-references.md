# Find references

As a reader
I want every place a name is used, not just where it is defined
so that I can see how a function is actually called before I read its
body.

## Refinement

* **Rewritten 2026-10-12 (P50)**: references come from the scope
  tier's `reference` symbols (`variable.function` and the like, by the
  rule files), which the index and the open documents' stores already
  hold (`symbol-index`, `source-outline`).
* **`sym.references`**, layer 2: `name`, or a position, or nothing,
  resolved to a name exactly as `sym.definition` does (one function,
  shared). It is name matching on use sites with no scope or type
  checking, so a common name returns uses of unrelated definitions
  that share it: the documented ceiling of this tier, not a bug.
* The answer is a `results` document, always, made as `goto-definition`
  makes its: id `results:sym.references:<name>`, one `line` block per
  reference reading `path:line:col: ` and the line's text, with a link
  to the location, grouped by path (same file as the position first,
  then same directory, then the rest; within a file by position);
  it becomes the current document, a jump. Two references on one line
  (`f(g(), g())`) are two entries with distinct columns. Zero
  references give a document with one notice line (`no references to
  <name>`) and no links, not an error, so `enter` on nothing does
  nothing and `nav.back` leaves.
* Definitions are not references: the definition line of `dispatch`
  is not in the list unless it also calls `dispatch`.
* **No index yet**: as `sym.definition`, it starts `sym.index` when
  none exists and answers from the open documents; the document's
  notice line then says `(indexing)`, and the result says `complete:
  false`.
* **Keys** (proposed, P50): vi `g r`; emacs `R`, alias `alt-,`; less
  `T`, less's "previous tag" key, the pair of `t`. `labels.toml`:
  `"sym.references" = ["links", "references"]`.
* Out of scope: read against write references, references in files
  without a rule file (silently absent), cross-language references.

## Adjusted 2026-10-14

Against goto-definition as built (orchestrator):

* **Take what goto-definition built, do not copy it**
  (`crates/codeless-core/src/commands/sym.rs`): `named` for the name
  and the root, `identifier_at`, the candidate source that
  `definitions` reads (the open documents' symbols and the index when
  it is of the root), generalised to a role so that both commands
  call one function; the start of `sym.index` when the session has
  none of the root (`start_index`, with its rule that a second key
  does not cancel the running job); `checked` and `READ_AT_MOST`
  (200; beyond them a last line `not listed: N more`, no link);
  `codeless_index::rank` for the order (same file, same directory,
  the rest; by path and position within each); `flat` and
  `results_document` in `commands/search.rs`. The line format and
  the link target are goto-definition's (`<path relative to the
  root>:<line>: ` and the trimmed line; link `<path>:<line>:<col>`,
  `%` as `%25`). What comes from a cache file is not trusted, exactly
  as there: a test with a hand-written cache as goto-definition's.
* **The result** is `name` (flat), `complete`, and `document` (the
  `results` document, as `search.filter_lines` returns its). The id
  is `results:sym.references:<flat name>`.
* **Notice lines**, no link: zero references give `no references to
  <name>`; when the answer is not complete a last line `(indexing:
  there may be more references)` follows the entries, or the notice
  reads `no references to <name> yet (indexing)`.
* **One reference is still a list**: the document is always made and
  becomes current, a jump; nothing is followed by itself. With no
  document open (`codeless run`, a served session before its first
  document) nothing is opened and the result is the answer.
* **Keys**: vi `g r`, emacs `R` with alias `alt-,`, less `T` in the
  document context; in less's cursor mode `T` falls through to it,
  as `t` does to go to definition (P56). Label `"sym.references" =
  ["links", "references"]`. The vi sheet gets one row more in its
  middle column: the tests that pin the sheet's row counts at 80x24
  and 80x25 (goto-definition, "After the orchestrator's rulings") get
  the new numbers, no layout code changes (P56: the sheet is not held
  to 80x24). Say in "As built" what moved below the first screen.
* The guide for the keys of code navigation is where goto-definition
  put `g d`; `docs/command-signatures.md`'s `sym.references` row
  gets the result's fields and the error 1002 (as the `sym.definition`
  row). No other contract change.

## Acceptance criteria

- [x] On the indexed fixture project with three call sites of
      `dispatch` in two files, `codeless ctl sym.references
      name=dispatch` makes a `results` document current whose
      `doc.blocks` has three lines in the stated order, each with a
      link; `view.follow` on the second opens that file at the call's
      line and column; `nav.back` returns to the list.
- [x] A line with `f(g(), g())` yields two entries for `g` with
      distinct columns; the definition line of `dispatch` is not among
      `dispatch`'s references.
- [x] A name used nowhere gives a document with the notice line and no
      links; `doc.info` on it reports kind `results`; it is the
      current document.
- [x] With the cursor on a call in the open fixture, `sym.references`
      with no parameters names it; on whitespace it is 1002
      `sym.no_identifier`.
- [x] `codeless run sym.references name=dispatch` in a project with a
      cache returns the document's info and its lines (the result of
      a layer-2 jump in `run`, as `search.filter_lines` returns its).
- [x] `keys.feed keys="g r"` in vi (and the emacs and less keys)
      dispatches `sym.references`; `keys.lint` passes.

## As built

* **`sym.references`** (`commands/sym.rs`, layer 2) reads what
  `sym.definition` reads: `definitions` became `symbols_named(..., role,
  ...)`, called with `Definition` by `sym.search` and `sym.definition`
  and with `Reference` here; `named`, `checked`, `READ_AT_MOST`,
  `ensure_index`, `rank` and `results_document` are shared. The list
  of entries (`path:line: text`, link `path:line:col`, `not listed: N
  more`) is one function, `entries`, which `sym.definition` calls too.
  The index needed no change: `lookup` already takes a role.
* **Result**: `name`, `complete`, `document` (the `results` document,
  serialised as `search.filter_lines` serialises it, so its lines are
  `document.text.text`). Notice lines as in the Adjusted section. With
  no document open nothing is opened and `document` is the answer.
* **Keys**: vi `g r`, emacs `R` and `alt-,`, less `T` (and so in
  less's cursor mode by fall-through, as `t`). Label
  `"sym.references" = ["links", "references"]`. `docs/configuration.md`
  has a section "Finding references"; the `sym.references` row of
  `docs/command-signatures.md` has the result's fields and 1002.
* **Moved below the first screen of the vi key sheet at 80x24**: `T
  show contents` and `w next pane` (two entries; `g r` is in the
  middle column after `g d`). At 80x25 `w` alone is below; at 80x26
  none is. The sheet is 22 table lines at `columns=3`. No layout code
  changed. `the_vi_sheet_at_80x24_is_drawn_character_for_character...`
  has the new rows; the 80x25 test became an 80x26 one.
* **Decided alone**: `T` in less no longer is "unbound" in the tests
  that said it waited for its command (`feed.rs`, `keys.rs`,
  `keymap/tests/less.rs`); the Toc, Dir and Results contexts of the
  less profile reach it by fall-through as they reach `t`. The
  results list is not a document of any project, so `sym.references`
  asked while it is current uses the working directory's project (as
  `sym.definition` does): go back first. Not changed.
* **Tests**: `crates/codeless-core/tests/sym_references.rs` (the
  six criteria's behaviour through dispatch, the cache not trusted,
  the hostile name), `crates/codeless/tests/sym_references.rs` (`codeless
  run`), `crates/codeless-core/tests/sym_references_keys.rs` and
  `crates/codeless-keymap/tests/sym_references_keys.rs` (keys, labels,
  lint).

## Execution notes

* **Crates:** codeless-core (`commands/sym.rs`), codeless-index
  (reference lookup), codeless-keymap (profiles, labels).
* **Commands:** sym.references (new).
* **Depends on:** goto-definition.
* **Model:** sonnet.
