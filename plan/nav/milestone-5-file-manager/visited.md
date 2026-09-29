# Visited files

As a reader
I want to see the distinct files I have visited in this project
so that I can find my way back to one without walking the whole
history stack.

## Refinement

* `nav.visited {}` returns `{ entries: [{path, last_visited_at?}] }`:
  the distinct set of document paths opened in this project,
  most-recently-visited first. Unlike `nav.history`, which can hold
  many entries for the same file at different positions, this list is
  deduplicated by path.
* Per session and persisted per project, per the milestone's design
  note: the in-memory list is authoritative while the session runs;
  at session start it loads the persisted list for the current
  project root (the same XDG-state-directory, per-project-root
  storage the `bookmarks` story uses) and merges newly visited paths
  into it as they occur.
* A visit is recorded wherever the milestone 1 shared history-push
  function records a jump's destination — `nav.goto`, `nav.follow`,
  `dir.enter` / `dir.up`, `bookmark.jump` — a single hook point,
  rather than scattering visit-recording across every command that
  can open something.
* Capped at the same default of 1000 entries `nav.history` uses,
  rather than inventing a separate, unresearched limit.

## Acceptance criteria

- [ ] After opening three distinct files via `nav.goto`, `nav.visited`
      lists all three paths.
- [ ] Opening the same file twice does not duplicate it in
      `nav.visited`; its position moves to most-recently-visited.
- [ ] `nav.visited` persists across a process restart for the same
      project root: a second process's `nav.visited` includes files
      visited by the first.
- [ ] A file visited under a different project root does not appear
      in `nav.visited` for the current one.
- [ ] `codeless ctl nav.visited | jq -r '.entries[].path'` lists the
      visited files through the command line, matching the milestone
      demo.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** nav.visited.
* **Depends on:** nav/milestone-1 (history), bookmarks (persistence
  mechanism).
* **Model:** sonnet.
