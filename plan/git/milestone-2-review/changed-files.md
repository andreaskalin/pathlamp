# Changed files

As a reviewer of agent-written code
I want a list of files changed in the working tree
so that I know where to look after an agent has run.

## Refinement

* Adds the `git.status` command: no required parameters, defaulting
  to the working tree the current session's root belongs to. Runs
  `git status --porcelain=v1` (stable, script-friendly format) as a
  subprocess.
* Result is a list of entries, each a path plus a status: added,
  modified, deleted, renamed (with the old path), or untracked.
  Untracked files are included — an agent creating a new file is as
  relevant to review as one editing an existing file.
* This is the layer-1/2 building block the `diff-document` and
  `gutter-marks` stories consume; it does not itself open any file.
* Synchronous: `git status` on an ordinary working tree is fast
  enough to stay well inside the one-frame budget, so no job wrapper.
* If `git` is missing or the session root is outside a working tree,
  returns error code 1004 (`data.kind` `git.unavailable`), the same
  convention as `git.blame`.
* Out of scope: turning an entry into a diff (`diff-document`) and
  any directory-pane presentation — this story only has to make the
  list reachable as data.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.** Git 1's runner
  (`commands/git.rs::run`) and job pattern; the results document
  builder `commands/search.rs::results_document(id, entries)` with
  `Entry { text, target }` and `flat` (make it `pub(crate)`; it is
  `pub(super)` today); `Open::jump_derived` to make the list current;
  the root as `sym.index` finds it (`commands/sym.rs::default_root`:
  the project root of the current document, else of the working
  directory, through `codeless_fs::project_root_of`); the results
  document's links, which `nav.follow` and Enter already open
  (`crates/codeless/tests/results_enter.rs`); `sym.references`'s
  rule that zero entries is a document with one notice line.
* **What the story got wrong or left open.**
  * The result is a `results` document, as the signatures table says,
    not a bare list: `results:git.status`, one line per entry
    (`M  src/main.rs`, `A  new.rs`, `D  gone.rs`, `R  old.rs -> new.rs`,
    `?? note.md`, the two status columns as git prints them), each
    line linking to the file's absolute path (the new path for a
    rename), current afterwards as a jump. The job's result is the
    document's info and `entries[]` (`path`, `status`: `added`,
    `modified`, `deleted`, `renamed`, `untracked`, `conflicted`;
    `old_path` for a rename; `staged`, `unstaged` booleans), so a
    script need not parse lines. With no change: one notice line
    `no changes` and empty `entries`.
  * Synchronous: no, a job (git 1's question 2).
  * `--porcelain=v1 -z --untracked-files=all` (question 5): `-z`
    gives names unquoted and NUL-separated (a rename is two records,
    new then old), so names with spaces, quotes or non-ASCII come
    through as they are; porcelain paths are relative to the
    repository root, and the root is `codeless_fs::project_root_of`,
    so no `rev-parse` call. The parser is pure in
    `codeless-git/src/status.rs`: records in, entries out.
  * The property test compared git with git. It is now a round trip:
    for any generated list of entries, formatted as porcelain `-z`
    records as git formats them, the parser gives the list back.
  * Where it runs: `git -C <root>`; the root's `.git` may be a file
    (worktree); git handles that.
* **Files touched:** `crates/codeless-git/src/status.rs` (new),
  `call.rs`, `lib.rs`; `crates/codeless-core/src/commands/git.rs`
  (registration), `commands/git_status.rs` (new), `commands/search.rs`
  (visibility of `results_document`, `Entry`, `flat`);
  `crates/codeless-core/tests/git_status.rs`,
  `crates/codeless/tests/git_status.rs` (new);
  `docs/configuration.md` (the Git section: what the list shows).
* **Split roles:** yes, by the sanitising trigger: file names from git
  are drawn (through `flat`).
* **Points 3**, unchanged. **Model:** sonnet.

## Acceptance criteria

- [ ] `codeless run git.status --wait` against a fixture repository
      with one modified, one staged and one untracked file returns the
      info of a `results` document `results:git.status` with three
      lines in git's two-column form, each linking to the file's
      absolute path, and `entries[]` with the matching `status`,
      `staged` and `unstaged`; the document is current afterwards.
- [ ] A renamed file (staged with `git mv`, then a further edit)
      reports `renamed` with `old_path` and the new path, its line
      `R  old -> new` linking to the new path.
- [ ] `git.status` on a repository with no changes returns a document
      with the one notice line `no changes` and empty `entries`, not
      an error; a new file in a new directory is listed by its own
      path, not as the directory.
- [ ] `git.status` outside any git repository ends its job with error
      code 1004, `data.kind` `git.unavailable`; a file name containing
      a raw ESC byte is shown with `^[` in `view.render`.
- [ ] Property test: for any generated list of entries, formatted as
      `git status --porcelain=v1 -z` formats them (renames as two
      records), the parser returns the same list.

## Execution notes

* **Crates:** codeless-git, codeless-core.
* **Commands:** `git.status` (new).
* **Depends on:** git 1 (the runner). Parallel to diff-document.
* **Model:** sonnet.
