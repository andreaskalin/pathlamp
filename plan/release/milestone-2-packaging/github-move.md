# The repository and CI on GitHub

As the owner
I want the repository and its CI on GitHub, with macOS and Windows
tested on every push
so that every platform the project claims is tested without minutes
to ration, and publishing runs from the same place.

## Refinement

* **Decided by Andreas, 2026-12-12 (P93 in `docs/decisions.md`):** the
  repository and CI move to GitHub, his private account
  `andreaskalin`, no GitLab mirror, together with the
  [rename](rename.md), so that URLs change once. He created the empty
  repository `git@github.com:andreaskalin/pathlamp.git` the same day.
* **Before the first push:** `gh auth status` shows `andreaskalin`
  active (done 2026-12-13). The remote goes through Andreas's SSH host
  alias `github-private`, which uses the key of his private account:
  `git@github-private:andreaskalin/pathlamp.git`; `ssh -T
  git@github-private` greets `andreaskalin` (2026-12-13).
* **What changes:**
  * `.gitlab-ci.yml` becomes `.github/workflows/ci.yml`: the jobs it
    has (linux-glibc, linux-musl, linux-no-tree-sitter, publish-check,
    multiplexer-smoke, publish on tags, install-smoke), plus macOS
    (`macos-latest`, Apple silicon), Windows (`windows-latest`) and
    Linux arm64 (`ubuntu-24.04-arm`) running `cargo xtask ci`. Every
    job still runs through `cargo xtask`, so the workflow stays thin.
  * `cargo xtask ci-container` reads `.gitlab-ci.yml` today
    (`xtask/src/container.rs`, `xtask/tests/container.rs`) to run the
    Linux jobs in local containers: **open question for Andreas**:
    teach it the workflow file, give it its own job list, or drop it.
  * `Cargo.toml` `repository`, the crates' README links,
    `crates/pathlamp/acknowledgements.md`, `docs/releasing.md`
    (trusted publishing from GitHub Actions instead of GitLab, the
    protected `v*` tags as a ruleset), `xtask/src/mux.rs`'s comment.
  * The `-o ci.skip` habit ends: pushes run CI.
  * Settings Andreas sets on GitHub: topics (terminal, tui, pager,
    markdown, markdown-viewer, code-viewer, rust, cli, ai-agents,
    agentic-coding), the wiki and projects off if he wants.
* **Adjusted against the code, 2026-12-13 (orchestrator):**
  * `ci-container` reads the workflow file instead of `.gitlab-ci.yml`
    (Andreas did not choose; the default proposed, so local and hosted
    CI run the same Linux jobs; to reverse if he wants). The Linux jobs
    run in the same images as now (`container: rust:1`,
    `rust:1-trixie` for multiplexer-smoke), so `ci-container` can keep
    running them locally.
  * Windows has never run the suite natively, and macOS only through
    reports. A first run that fails there for reasons other than the
    move (a test or a feature, not the workflow) does not grow this
    story: the job stays in the workflow, marked
    `continue-on-error: true` with a comment naming the bug story, and
    each failure becomes a release 2 bug story. The Linux jobs must
    pass.
  * The agent does not push; the orchestrator pushes `main` after the
    merge, watches the runs and sends failures back.
  * GitHub settings that are Andreas's: the `release` environment, a
    ruleset protecting `v*` tags, crates.io's trusted publisher entry
    (at crate-publish), topics.
* **The GitLab project** stays as it is, archived by Andreas when he
  likes; no mirror.
* **Points:** 5 (draft; adjust against the code before dispatch).
  **Model:** opus.

## Acceptance criteria

- [x] The history is on GitHub (`main`), pushed from `andreaskalin`.
- [x] A push runs the workflow: Linux glibc, musl, no tree-sitter,
      arm64, macOS and Windows, each `cargo xtask ci` (or its job's
      xtask command). The Linux jobs pass; a macOS or Windows failure
      that is not the workflow's is a bug story, and its job is marked
      `continue-on-error` naming it. When macOS passes, it proves
      socket-lock-file's AC1, which is then ticked.
- [x] The publish job runs only on `v*` tags, with crates.io trusted
      publishing from GitHub Actions, as `docs/releasing.md` says.
- [x] No tracked file names GitLab except history (decisions, the
      journal, research, dated notes); `ci-container` is done as
      Andreas chose.

## As built

* 2026-12-13: merged and pushed; `origin` is
  `git@github-private:andreaskalin/pathlamp.git`, the GitLab remote is
  kept as `gitlab`. The first runs failed every suite job; fixed in
  turn: git's ownership check in the containers (`safe.directory`
  system-wide, since `cargo xtask ci` gives the tests their own HOME),
  zombies without an init process (`options: --init`, accepted by
  `ci-container`), and the bug stories sym-tests-without-tree-sitter,
  layout-ceiling-arm64 and search-budget-on-runners. Run 49100110049
  passed every Linux job (glibc, musl, no tree-sitter, arm64,
  publish-check, multiplexer-smoke). macOS and Windows ran
  `continue-on-error`, naming clippy-macos and fmt-windows-command-line.
* After the move, P96: CI runs daily, on demand, on `v*` tags and pull
  requests, not on every push; the publish job needs every check job.
* "A push runs the workflow" held at the time of the move; since P96 a
  push alone does not, the daily and manual runs do.

## Execution notes

* **Files:** `.gitlab-ci.yml` → `.github/workflows/ci.yml`,
  `xtask/src/container.rs`, `xtask/tests/container.rs`,
  `xtask/src/mux.rs`, `Cargo.toml`, `docs/releasing.md`,
  `crates/pathlamp/README.md`, `crates/pathlamp/acknowledgements.md`;
  the plan's stories that name GitLab as their future (release-builds,
  release-pipeline, crate-publish, term 5's macos and windows).
* **Depends on:** the rename (same day; the rename first, so the
  first push already has the new name).
