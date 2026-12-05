# A project search covers the ignored folder I am reading in

As a reader who keeps notes in a gitignored folder (`untracked/`)
I want a project search started there to search that folder too
so that what I opened is not left out of what I search.

## Refinement

* **From Andreas, 2026-11-15.** He keeps a gitignored folder
  `untracked/` (its own `.gitignore` holds `*`) of notes and temporary
  files and reads them in codeless. A project search (the `project`
  prompt, `search.tree` with the defaults) starts at the project root
  of the current document and follows the ignore rules, so it leaves
  out the very folder he is reading in.
* **Rule (agreed in the chat of 2026-11-15, option 1).** When the
  current document lies inside a directory the ignore rules leave out,
  a `search.tree` with the default `path` and `ignore` searches the
  project as now **and** that ignored directory (the outermost ignored
  ancestor of the document below the project root), with the ignore
  rules switched off inside it only. An explicit `path` or `ignore`
  changes nothing of this. Binary files stay out.
* The results show those files as any other (paths relative to the
  project root); the job's result says which directory was added
  (`also: "untracked"`), and the results document's notice line names
  it.
* **Not done** (dropped in the same chat): filter words in the prompt
  line (`in:`, `type:`), which would break a literal search for them,
  and a key that cycles the scope in the prompt.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] Reading `untracked/notes.md` (gitignored by `untracked/.gitignore`
      holding `*`), a project search for a word in it finds it, and
      still finds the word in tracked files; reading a tracked file,
      the same search does not search `untracked/`.
- [ ] With `path=` or `ignore=` given, nothing is added.
- [ ] `node_modules` beside it (also ignored) is not searched: only the
      directory the document lies in is added.

## Execution notes

* **Crates:** codeless-core (`commands/search_tree.rs`), perhaps
  codeless-fs (asking the ignore rules whether a path is ignored).
* **Contract:** the `search.tree` row (`also`), by the orchestrator.
* **Depends on:** tree-search-file-size (same files).
