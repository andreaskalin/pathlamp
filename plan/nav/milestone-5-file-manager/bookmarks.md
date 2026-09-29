# Bookmarks

As a reader
I want to bookmark a directory by name and jump back to it later, in
a future session
so that I don't have to retype or re-navigate to the places I use
often in a project.

## Refinement

* Commands in the `bookmark` namespace: `bookmark.set { path?,
  name }`, `bookmark.list {}`, `bookmark.delete { name }`,
  `bookmark.jump { name }` — the same verb shape as milestone 1's
  `mark.*` commands (set / list / delete / jump), for a familiar
  vocabulary, but a separate namespace and storage from marks:
  bookmarks are named, unbounded, and persist across sessions, where
  marks are single-letter and session-scoped.
* `path` defaults to the currently open directory when omitted, so
  bookmarking "here" needs only a name.
* Bookmarks persist in the XDG state directory, keyed per project
  root, per the milestone's design note, using the same project-root
  definition `fs.resolve` established in milestone 2.
* `bookmark.jump` is a jump: it opens the bookmarked directory via
  `dir.open` and pushes history through the shared push function from
  milestone 1.
* A bookmark to a path that no longer exists is not silently removed.
  `bookmark.list` marks it as stale; `bookmark.jump` on it
  returns error 1001.
* The on-disk storage format is a private detail of codeless-nav, not
  a public contract beyond the shape of these commands' results.

## Acceptance criteria

- [ ] `bookmark.set name=proj path=.` then `bookmark.list`
      includes an entry with that name and path.
- [ ] `bookmark.jump name=proj` opens that directory and pushes
      the previous location onto history.
- [ ] `bookmark.delete name=proj` removes it; a following
      `bookmark.jump name=proj` returns error 1001.
- [ ] Bookmarks set in one process are visible to `bookmark.list`
      in a fresh process started against the same project root.
- [ ] A bookmark whose path has been deleted from disk since it was
      set is still listed by `bookmark.list`, marked stale, and
      `bookmark.jump` on it returns error 1001.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** bookmark.set, bookmark.list, bookmark.delete,
  bookmark.jump.
* **Depends on:** nav/milestone-1 (history), nav/milestone-2
  (resolve, for the project root), nav/milestone-3
  (directory-document).
* **Model:** sonnet.
