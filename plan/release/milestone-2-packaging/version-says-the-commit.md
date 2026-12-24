# A build from the repository says its commit in `--version`

As the maintainer who gets a bug report
I want `pathlamp --version` of a build from the repository to say its commit
so that I know which code it is about.

## Refinement

* **Decided (Andreas, 2026-12-24):** after 0.1.0 is published, `main` goes on and
  still says 0.1.0. A build from the repository says the commit too, such as
  `pathlamp 0.1.0 (3f2a91c)`; the published version says `pathlamp 0.1.0`, so
  that a script that reads it is right. P95 had left this for a story of its own.
* To find out: how the build learns it without a dependency, a C library or a
  need for git (a build script that asks `git rev-parse` and is content without
  an answer); that a crate from crates.io never asks the repository it happens to
  be unpacked in; that a change of commit does not build everything again; a tree
  with changes that are not committed (`3f2a91c+`); a build at the tag of its own
  version says the version alone; what `scripts/install-smoke.sh` compares, and
  `session.info` or another command that gives the version.

## Acceptance criteria

- [ ] A build from a clone says the version and the short commit, with a sign for
      changes not committed; one at the tag, and one of the packaged crate, says
      the version alone.
- [ ] It builds without git and outside a repository.
- [ ] The tests, the man page and the generated documents do not depend on the
      commit.

## Execution notes

* **Crates:** pathlamp. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Settled by the orchestrator (2026-12-24)

* **Only a release build says the commit** (`PROFILE` is `release`): a change of
  commit would else build the crate and its hundred test programs again. A debug
  build says the version alone, and the tests are as they were.
* A build script of the crate `pathlamp`, without a dependency, asks git; the answer
  is seven characters or more, as git gives it. It says nothing, and the build goes
  on, when git is not there or fails.
* It asks only when the crate is where it is in this repository: git's prefix for the
  manifest's directory is `crates/pathlamp/`, and there is no `.cargo_vcs_info.json`
  (a packaged crate has one). So a crate unpacked in another repository says nothing.
* At the tag of its own version (`v0.1.0` on `HEAD`) it says the version alone.
* **No sign for changes not committed:** the script does not run again when a file of
  another crate changes, so the sign would lie. The commit is the one it was built on.
* It runs again when `HEAD`, the branch it names or the packed refs change, also in a
  worktree, where `.git` is a file; not otherwise.
* `--version` and `-V` only: `pathlamp 0.1.0 (3f2a91c)`. The man page, the completions
  and `--help` never say it. `scripts/install-smoke.sh --path` accepts both forms for
  a build from the repository; `--registry` the version alone.
