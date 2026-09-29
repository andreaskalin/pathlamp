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

## Acceptance criteria

- [ ] `scope=subtree path=crates` restricts matches to files under
      `crates/`.
- [ ] `scope=types types=["rust","markdown"]` matches only `.rs` and
      `.md` files, skipping other text files in the fixture tree.
- [ ] `scope=text` searches every non-binary fixture file and skips a
      binary fixture.
- [ ] `scope=visited` on a fixture session that opened two of five
      files searches only those two.
- [ ] `ignore=false` includes a file listed in `.gitignore` that is
      excluded by default.
- [ ] An unknown type name in `types` returns error -32602.

## Execution notes

* **Crates:** codeless-search, codeless-fs (ignore rules, type
  definitions)
* **Commands:** `search.tree` (extended parameters; no new command
  name)
* **Depends on:** tree-search, nav/milestone-1, nav/milestone-3
* **Model:** sonnet
