# Change marks in the gutter

As a reviewer of agent-written code
I want added, changed and removed lines marked in the gutter while
reading the file normally
so that I see what changed without switching to a separate diff view.

## Refinement

* Adds a per-line change-status option to `codeless-layout`, the same
  way `docs/architecture.md` already treats line numbers as a layout
  option: given the hunk data from `git.diff` for the open file, mark
  each gutter line `added`, `changed` (a line present on both sides
  but different) or `removed` (a deletion anchored at the following
  surviving line, since a removed line has no position of its own in
  the current file).
* The change data comes from the same `git.diff` parsing the
  diff-document story built; this story does not add a second way of
  computing hunks. No new command is added — the normal document view
  simply carries an extra, optional layer of gutter data when the
  open file is inside a git working tree with uncommitted changes.
* When the file has no git changes, or is outside a working tree, the
  gutter carries no marks and behaves exactly as it does today — this
  is a strict addition, not a change to files with nothing to mark.
* The file must be re-diffed on reload (`doc.reload`) so marks stay
  correct as an agent keeps editing; a stale mark pointing at a line
  that no longer differs is the failure mode this guards against.
* Out of scope: the diff document itself and hunk navigation, both
  covered by the other stories in this milestone; this story is only
  the gutter over the *normal* view.

## Acceptance criteria

- [ ] Opening a fixture file with one added line, one changed line and
      one deleted line shows the correct mark at each affected line
      number in the gutter data returned for that view.
- [ ] Opening a fixture file with no uncommitted changes shows no
      marks.
- [ ] After editing the fixture file on disk and reloading the
      document, the marks reflect the new diff, not the old one.
- [ ] A removed line (present in the last commit, absent from the
      working tree) is represented as a marker anchored at the
      surviving line following the deletion, not as a phantom line
      number that does not exist in the file.
- [ ] `view.render` on a fixture file with a known one-line change
      includes the gutter mark for that line in its rendered output.

## Execution notes

* **Crates:** codeless-git, codeless-layout, codeless-core.
* **Commands:** none (extends the layout data behind existing view
  commands; no new command name).
* **Depends on:** diff-document.
* **Model:** sonnet.
