# A line that is not UTF-8 does not end an ignore file

As a reader of a project with old file names
I want the rules after a line in another encoding to hold
so that what the project leaves out is left out.

## Refinement

* **Found 2026-12-27** by the review of project-files-looked-at-first; older: the `ignore` crate does the same, and
  `add_text` in `crates/pathlamp-fs/src/rules.rs` was made to agree with it. A `.gitignore` ends silently before the
  first line that is not UTF-8, so that one line turns off all rules after it. git reads bytes and goes on.
* **Settled:** the line is passed over and the ones after it hold. Whether a rule in another encoding can itself hold, as
  it does for git, is looked at; if it cannot, the message for files left out names the file.

## Acceptance criteria

- [x] The rules before and after a line that is not UTF-8 hold, in each of the ignore files, for `search.tree`,
      `search.files`, `fs.list` and the ignored directory of a document.
- [x] A rule that is left out for its encoding is said.

## Execution notes

* **Crates:** pathlamp-fs. **Split roles** (P100). After tags-and-ignores-in-bounds.
* **Points:** 1. **Model:** opus.

## As built (2026-12-31)

* An ignore file is read as bytes. A line that is not UTF-8 is a rule like the others and holds for the names in its encoding, so that no rule is left out for that and nothing needs to be said.
* `red` proven for eb5570ba9 and f3e9ae7d6.
* **Verified:** with ignore-rules-as-git-reads-them.
