# Git is asked in the directory itself, also when its name is not UTF-8

As a reader with old directories
I want git asked about the directory I am in
so that the answer is not an error, or that of another one.

## Refinement

* **Found 2026-12-27** by the work on git-runs-nothing-of-a-project; older. `run` in `commands/git.rs` gives git the
  directory as `-C` with `dir.display()`, which puts U+FFFD in the place of what is not UTF-8. `git.status` then fails;
  or, when there is a twin directory with U+FFFD in its name, the repository there answers.
* The arguments of `spawn::RunSpec` are `String`s. It takes the directory, or all arguments, as the system's own
  strings instead; the paths in the variables (`GIT_DIR`, `GIT_WORK_TREE`) are so already.
* A file whose own name is not UTF-8 is another matter: documents have their paths as text.

## Acceptance criteria

- [x] In a directory whose name is not UTF-8, `git.status` lists the changes of the repository there, at its top and
      in a directory below.
- [x] With a twin directory that has U+FFFD in its name, the answer is never the twin's.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-platform. **Split roles** (P100). Unix only: the tests need such a name.
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-31)

* The arguments of `spawn::RunSpec` are the system's own strings (`Vec<OsString>`), so `-C` and `core.hooksPath` carry the bytes of the path.
* `red` proven for 70df170db.
* **Verified:** a fresh review found no fault in it.
* Not mended, also in 0.2.2's way of doing it: `git.status` gives the paths of its entries as text, so that following one in such a directory can open the file of a twin.
