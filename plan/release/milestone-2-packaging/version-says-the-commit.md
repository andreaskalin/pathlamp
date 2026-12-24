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
