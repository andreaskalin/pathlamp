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

- [x] A build from a clone says the version and the short commit, with a sign for
      changes not committed; one at the tag, and one of the packaged crate, says
      the version alone.
- [x] It builds without git and outside a repository.
- [x] The tests, the man page and the generated documents do not depend on the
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

## Test writer's notes (2026-12-24)

Shape:

* `crates/pathlamp/build_commit.rs`: `ask(&Build { profile, manifest_dir, version, git })
  -> Answer { commit, watch }`. `git` is the program to run, so a test can name one that
  is missing or fails. `watch` is what `build.rs` gives to `rerun-if-changed`; a path
  that is not there would run the script at every build, so each must exist.
* `crates/pathlamp/build.rs` calls it with `PROFILE`, `CARGO_MANIFEST_DIR`,
  `CARGO_PKG_VERSION` and `git`, and gives the commit as
  `cargo::rustc-env=PATHLAMP_BUILD_COMMIT=...`. The stub does none of this.
* `main.rs`: `command_saying(commit)` is the command of a build that says `commit`;
  `cli_command()` is to pass it `option_env!("PATHLAMP_BUILD_COMMIT")`. The unit tests
  (`version_commit_tests`) need `generate::render` to leave the commit out even when it
  is handed a command that says it.
* `crates/pathlamp/tests/build_commit.rs` asks `ask` about small repositories, and builds
  a tiny crate with a copy of `build.rs` and `build_commit.rs` (a third file of the
  script has to be added to the list there). `xtask/tests/install_smoke.rs` runs the
  script with a fake `cargo` on `PATH`.

Not tested:

* That `cli_command()` reads `PATHLAMP_BUILD_COMMIT`: only a release build of the whole
  binary shows it. Check once by hand: `cargo build --release -p pathlamp`, then
  `--version`.
* A branch whose loose ref is missing (packed) gets one at the next commit, which changes
  neither `HEAD` nor `packed-refs`; the packed test fails for a script that watches only
  those.
* A tag made after a build changes nothing that is watched as the story has it, so a
  rebuild at the tag may still say the commit. Neither way is tested.


## Implementer's notes (2026-12-24)

* git is asked with `rev-parse` and `symbolic-ref`, without the variables that
  would point it at another repository (`GIT_DIR` and the like).
* A branch that is only in the packed refs has no file of its own to watch: the
  nearest directory that is there is watched until the next commit makes one.
  Until then another branch's new ref in it also runs the script again.
* `generate::built` puts the plain version back, so no generated file depends on
  the commit.
* Not handled: a repository with the `reftable` ref format, where `HEAD` and the
  branch are not files that change. A rebuild there would keep the old commit.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 3 of 3. Full `xtask ci`:
915 groups of tests passed and one failed, a random case of the layout that this
story does not touch (narrow-quoted-code-cell); the steps after the tests were run by
themselves and passed. The orchestrator read the diff. A repository whose references
are kept as a `reftable` keeps the commit of the first release build: not covered.
