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
  active (done 2026-12-13). Plain `github.com` in Andreas's SSH
  configuration uses the `andreaskalin-rs` key (his customer
  repositories need it), so the remote goes through the host alias
  `github-private`, which uses his private key:
  `git@github-private:andreaskalin/pathlamp.git`; `ssh -T
  git@github-private` greets `andreaskalin` (2026-12-13). Never
  `andreaskalin-rs`.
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
* **The GitLab project** stays as it is, archived by Andreas when he
  likes; no mirror.
* **Points:** 5 (draft; adjust against the code before dispatch).
  **Model:** opus.

## Acceptance criteria

- [ ] The history is on GitHub (`main`), pushed from `andreaskalin`.
- [ ] A push runs the workflow: Linux glibc, musl, no tree-sitter,
      arm64, macOS and Windows, each `cargo xtask ci` (or its job's
      xtask command), and they pass; macOS proves socket-lock-file's
      AC1, which is then ticked.
- [ ] The publish job runs only on `v*` tags, with crates.io trusted
      publishing from GitHub Actions, as `docs/releasing.md` says.
- [ ] No tracked file names GitLab except history (decisions, the
      journal, research, dated notes); `ci-container` is done as
      Andreas chose.

## Execution notes

* **Files:** `.gitlab-ci.yml` → `.github/workflows/ci.yml`,
  `xtask/src/container.rs`, `xtask/tests/container.rs`,
  `xtask/src/mux.rs`, `Cargo.toml`, `docs/releasing.md`,
  `crates/pathlamp/README.md`, `crates/pathlamp/acknowledgements.md`;
  the plan's stories that name GitLab as their future (release-builds,
  release-pipeline, crate-publish, term 5's macos and windows).
* **Depends on:** the rename (same day; the rename first, so the
  first push already has the new name).
