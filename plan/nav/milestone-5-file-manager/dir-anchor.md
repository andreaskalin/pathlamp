# A typed path from a directory listing resolves inside it

As a reader
I want a relative path typed while a directory listing is current to be
taken inside that directory
so that `g o a.txt` (and a bookmark or a prompt completion) from
`docs/` finds `docs/a.txt`.

Found on 2026-10-27 by the nav 5 milestone-end mutants test pass.

## Refinement

* quick-go's `resolve_path` (`crates/codeless-core/src/commands/fs.rs`)
  takes a relative path beside the current document, through
  `document_anchor`. Its doc comment says that for a directory document
  the anchor is "a name inside it", so the parent is the directory
  itself. It returns `dir/.`, and `Path::parent` of `dir/.` is the
  directory's own parent (the trailing `.` is dropped as a component),
  so the path is looked up beside the directory, not in it.
* Fix the anchor so that relative paths resolve inside a directory
  document, for `nav.goto`, `prompt.complete`'s path provider and
  `bookmark.set`. The order after "beside" (project root, then the
  working directory) is unchanged.
* The unit test `fs::tests::the_anchor_of_a_file_is_its_path_and_of_a_directory_a_name_inside_it`
  pins the anchor's text today (`dir/.`); change it to what the fix
  needs, keeping its intent: the anchor's parent is the directory.

## Acceptance criteria

- [x] `dir.open path=<base>/sub` then `nav.goto path=a.txt`, with
      `sub/a.txt` present and no `<base>/a.txt`, opens `sub/a.txt`.
- [x] `prompt.complete` of a path from a directory document lists the
      entries of that directory (`a.` → `a.txt`).
- [x] `bookmark.set name=x path=a.txt` from that directory stores
      `<base>/sub/a.txt`.
- [x] A file document still resolves beside the file (quick-go's tests
      pass unchanged).

## Execution notes

* **Crates:** codeless-core (`commands/fs.rs`), tests.
* **Commands:** `nav.goto`, `prompt.complete`, `bookmark.set` (behaviour
  only).
* **Depends on:** quick-go, bookmarks (merged).
* **Model:** sonnet.
* **Points:** 1.

## As built (2026-10-27)

* `document_anchor` (`commands/fs.rs`) is replaced by
  `document_base(open) -> Option<PathBuf>`: the directory relative paths
  are taken in (a file's parent; a directory document itself). No made-up
  child name. `resolve_path` (project root from the base),
  the prompt path provider and `bookmark.set` (its `here` helper is gone)
  use it.
* `codeless_nav::complete_path`'s `from` parameter is now the base
  directory instead of a document path (it no longer calls `.parent()`);
  its tests pass the directory.
* Unit test `fs::tests::the_base_of_a_file_is_its_directory_and_of_a_directory_itself`
  replaces `the_anchor_of_a_file_is_its_path_and_of_a_directory_a_name_inside_it`.
* Tests: `goto_paths::a_relative_path_from_a_directory_listing_is_taken_inside_it`,
  `prompt_complete::a_relative_path_from_a_directory_listing_completes_inside_it`,
  `bookmarks::a_relative_path_from_a_directory_listing_is_bookmarked_inside_it`.
