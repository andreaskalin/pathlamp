# The outline of an open diff, named by its path

As an agent or a script reading a diff codeless has open
I want `doc.outline path=<its id>` to give the open document's headings
so that naming a document gives the same answer as making it current.

## Refinement

* **Found 2026-12-10** by git-2-mutants-core (git 2's milestone-end
  mutants): four mutants of `doc.outline`'s arm `Asked::Other(Some(document))
  if document.kind == DocumentKind::Diff` (`crates/codeless-core/src/commands/doc.rs`)
  survive, because the arm is never reached.
* **Cause, read from the code:** `asked` (`commands/sym.rs`) looks the
  path up among the open documents only to find a `source` one. Any
  other open document named by `path` (a `diff` such as
  `git:diff:/abs/file` or `git:show:<id>`, a `results` document) is
  parsed again from disk with `parse(path, …)`: for an id that is no
  file this is an error, for a file it ignores the open revision.
  `doc.text` and `doc.blocks` answer from the open document; the
  first test confirms the bug before anything changes.
* **The fix:** `asked` gives `Asked::Other(Some(<the open document>))`
  when `path` names an open document that is not `source`, so the
  existing arms (diff headings, no headings, markdown) answer from it.
  A path that is not open is parsed as today.
* The `doc.outline` row in `docs/command-signatures.md` gains: "a
  `path` that is open gives the open document's headings", as
  `doc.text` says (the orchestrator writes it before dispatch).
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] With a `git.diff` document open and another document current,
      `doc.outline path=<the diff's id>` gives the diff's `@@`
      headings (red before the fix); the same for a `git.show`
      document with several files (file paths level 1, hunks level 2).
- [x] `doc.outline path=<a results document's id>` gives no headings,
      not an error.
- [x] An open markdown file changed on disk but not reloaded: its
      outline by path is the open revision's.
- [x] A path that is not open is parsed from disk as before; a source
      file's outline is unchanged (open or not).
- [x] `cargo mutants` on `doc.outline`'s handler and `asked` finds
      none missed.

## Execution notes

* **Files:** `crates/codeless-core/src/commands/sym.rs` (`asked`),
  `crates/codeless-core/src/commands/doc.rs` (the arms, if any
  become redundant), tests in `crates/codeless-core/tests/`
  (`git_diff_outline.rs` and the outline tests).
* **Depends on:** nothing.

## As built

* `asked` (`commands/sym.rs`) gives `Asked::Other(Some(<the open
  document>))` when `path` names an open document that is not `source`;
  the existing arms of `doc.outline` answer from it. A path that is not
  open is parsed as before; a source file is handled as before.
* Found by the mutants run: a `results` document was read as markdown
  (a results line such as a file named `# notes.txt` became a heading);
  `has_no_outline` (`commands/doc.rs`) now includes `results`, so a
  results document has no headings by path and as the current document.
* Tests: `crates/codeless-core/tests/git_diff_outline.rs` (diff and
  show by id, red before the fix) and
  `crates/codeless-core/tests/outline_open_document.rs` (results by id,
  results never read as markdown, markdown not reloaded, help by id: red
  before the fix, except help; a markdown file not open and a source file
  open or not held from the start).
* Mutants (`doc.outline`'s arms at `doc.rs` 350-370, `has_no_outline`,
  `asked`): 17, 13 caught, 1 unviable, 3 missed at first. Two (the
  `Diff` and `has_no_outline` arm guards forced true) are killed by the
  help-by-id test. One is equivalent: the `Markdown` arm's guard forced
  false sends a markdown document to the last arm, which parses its text
  again to the same document; the arm only saves that parse.
* `cargo mutants` in a copy needs `--copy-vcs true`: `fs_root` needs a
  `.git` in the copy.
