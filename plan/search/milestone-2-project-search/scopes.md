# Search scopes

As a script author
I want to choose what `search.tree` searches
so that a search covers a subtree, a file type, all text files, or
the files I have visited.

## Refinement

* Four scopes, per the milestone design note: `scope=subtree
  path=DIR`; `scope=types types=["rust","markdown"]`, using the
  `ignore` crate's built-in type definitions; `scope=text`, every
  non-binary file; `scope=visited`, files visited in this session.
* Ignore rules default on for every scope and can be switched off with
  `ignore=false`.
* Binary detection reuses `grep-searcher`/`ignore`'s own heuristic, so
  `scope=text` agrees with `fs.classify` (navigation track) about what
  counts as binary.
* An unknown name in `types` returns error -32602.
* For `scope=visited`, the `search.tree` command handler in
  `codeless-core` takes the distinct paths in the session's history
  (nav/milestone-1) and passes them to `codeless-search` as an explicit
  list of paths to search — the same underlying function that
  `scope=subtree` uses on a directory's walked list. `codeless-search`
  itself never depends on `codeless-nav`.
* When the persisted per-project visited list arrives
  (nav/milestone-5, `nav.visited`), the handler takes the paths from
  there instead, and the scope then also covers earlier sessions. No
  change to `codeless-search` is needed for that.
* Out of scope: user-defined type globs beyond the `ignore` crate's
  built-in set.

## Adjusted (2026-10-15, against the code)

* **What exists and is reused.** Most of the story is built:
  `codeless_fs::walk_while` honours `.gitignore` and `.ignore` and
  leaves dotfiles out by `WalkOptions { ignore, hidden }`, and lists
  only the files `codeless_fs::classify` calls text (extension first,
  then a NUL in the first 8 KiB), which is also what `fs.classify`
  answers and what `doc.open` refuses as binary. So `scope=text` is the
  default walk with nothing added, and the design note's "the
  heuristic `grep-searcher` and `ignore` use" is stale: the heuristic
  is `classify`'s, and no `grep-*` crate is added (tree-search).
  `subtree` is tree-search's default: a walk under `path`. The visited
  files of this session are the distinct paths of
  `Open::history().entries()` (`codeless_nav::HistoryStack`) and of
  `Open::documents()`; `nav.visited` (nav 5) does not exist yet, and
  when it does the handler takes the list from there, as the story
  says.
* **What changes.**
  * `types`: `ignore::types::TypesBuilder::new().add_defaults()`,
    `select(name)` per name, `build()`; an unknown name fails there and
    is `-32602 search.unknown_type` with `data.types` listing the
    unknown names, before any job starts. `ignore` is a dependency of
    codeless-fs only and stays so: codeless-fs gains the type selection
    (a `types: Vec<String>` on `WalkOptions`, or a `file_types` beside
    `walk_while`, the implementer's choice; `ignore`'s `Types` never
    leaves the crate), and `codeless_search::tree` passes names
    through. `types` without `scope=types`, or `scope=types` without
    `types`, is `-32602 rpc.invalid_params`.
  * `ignore=false` is `WalkOptions { ignore: false, hidden: true }`:
    the design note counts hidden files among the ignore rules, so
    both go off together; `.git` is never entered either way
    (question 4).
  * `scope=visited` is the one scope with no walk: the handler in
    `commands/search_tree.rs` collects the paths (files that exist,
    under no root restriction; `results:`, `help:` and directory
    documents left out, in most-recent-first order), and
    `codeless_search::tree` takes an explicit path list through the
    same reading-and-matching function the walk feeds. `path` and
    `ignore` are not accepted with it (`-32602`).
  * `path` is the directory walked for `subtree`, `types` and `text`
    alike (default: the project root), so `scope=types path=crates` is
    a typed search of a subtree. The result's `path`s are relative to
    `path`'s project root, as tree-search defines.
* **Files touched:** `crates/codeless-fs/src/walk.rs` and
  `tests/walk.rs` (types), `crates/codeless-search/src/tree.rs`
  (scope enum, the explicit list), `crates/codeless-core/src/commands/search_tree.rs`
  (parameters, visited), tests under `crates/codeless-core/tests/`
  (throwaway trees made as `codeless-fs/tests/walk.rs` makes them: a
  `.gitignore`, a dotfile, a binary file, `.rs`, `.md` and `.txt`
  files), the generated command reference.
* **Split roles:** none.
* **Points 5 → 4**: the walker, its ignore rules and the binary
  detection exist; what is left is the type selection, the visited
  list and the parameter checks.
* **Model:** sonnet.

## As built (2026-10-18)

* **codeless-fs:** `FileTypes::new(&[String])` (names from `ignore`'s
  default type definitions; the error is the list of unknown names, in
  order) and `walk_typed_while(root, options, Option<&FileTypes>,
  keep_going)`; `walk_while` is it with `None`. `WalkOptions` stays
  `Copy` and unchanged; `ignore`'s `Types` does not leave the crate.
* **codeless-search:** `tree::search` gained a `types:
  Option<&FileTypes>` parameter; `tree::search_list(paths, matcher,
  keep_going, found)` reads an explicit list, both through one
  read-and-match function.
* **codeless-core, `search_tree.rs`:** `scope` is `subtree`, `types`,
  `text` or `visited`; `types` and `ignore` are new parameters. `text`
  and `subtree` are the same walk (the walk lists text files only).
  `ignore=false` is `ignore: false, hidden: true`. The parameter checks
  and the root choice run before any job starts. `visited` is the
  current document, then the history most recent first, then the other
  open documents, distinct, leaving out `results`, `help` and
  directory documents and what is not a file; result paths are
  relative to the project root the search would take without `path`
  (the results document's `Growth` has one base), and absolute for a
  file outside it.
* **Review item (results document as the starting point):** the
  handler remembers the project (`base_of` of the root) the last
  path-based search searched; a search with no `path`, run while
  `results:search.tree` is the current document, takes it, otherwise
  `default_root` as before. A `visited` search leaves the remembered
  project as it was. Deviation to note: the project, not the directory
  `path` named, is remembered, so `path=crates` then a pathless search
  searches the whole project.
* **Tests:** `crates/codeless-fs/tests/walk.rs`, the unit tests of
  `tree.rs`, `crates/codeless-core/tests/search_scopes.rs`.

## Acceptance criteria

- [ ] `scope=subtree path=crates` restricts matches to files under
      `crates/`; `scope=types path=crates types=["rust"]` to `.rs`
      files under it.
- [ ] `scope=types types=["rust","markdown"]` matches only `.rs` and
      `.md` files, skipping a `.txt` file in the throwaway tree.
- [ ] `scope=text` searches every non-binary file of the throwaway
      tree and skips one with a NUL byte and one with a binary
      extension (`.png`), the files `fs.classify` calls binary.
- [ ] `scope=visited` in a session that opened two of five files
      searches only those two; `scope=visited path=x` is `-32602`.
- [ ] `ignore=false` includes a file listed in `.gitignore` and a
      dotfile, both excluded by default; `.git/` is searched by
      neither.
- [ ] An unknown type name in `types` is `-32602 search.unknown_type`
      naming it in `data.types`, and `job.list` shows no new job.

## Execution notes

* **Crates:** codeless-fs (type selection), codeless-search (scopes
  in the tree module), codeless-core (parameters, the visited list)
* **Commands:** `search.tree` (extended parameters; no new command
  name)
* **Depends on:** tree-search, nav/milestone-1, nav/milestone-3
* **Model:** sonnet
