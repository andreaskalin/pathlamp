# Windows, best effort

As a reader
I want pathlamp to at least build and run on Windows Terminal, even
without suspend
so that a Windows user isn't completely excluded, without pathlamp
promising more than it can honestly deliver there.

## Refinement

* Windows (Windows Terminal / ConPTY) is best-effort per
  `architecture.md`'s platform table: it must build and pass a smoke
  test, not more. This story does not chase feature parity with Linux
  or macOS.
* No `SIGTSTP` exists on Windows, so `term.suspend` reports error code
  1004 (unavailable) with a clear message on this platform, rather
  than attempting anything — matching `windows`'s row in the
  portability table ("make the key a no-op with a message"). This is
  a platform branch entirely inside `pathlamp-platform`'s `signals` module;
  the command itself (`term.suspend`) behaves the same everywhere,
  only its platform backend differs.
* The control socket becomes a named pipe on Windows, per
  `command-api.md`'s wire protocol ("a Unix stream socket. On Windows,
  a named pipe"). The `interprocess` crate (0BSD OR Apache-2.0)
  abstracts both transports behind one interface, used from
  `pathlamp-platform`'s `ipc` module and consumed by `pathlamp-rpc`, so
  `pathlamp-rpc` itself stays free of `cfg(windows)`.
* Clipboard on Windows uses `clip.exe`, following the same external-
  command pattern `native-clipboard` already established (not a
  linked library), added as a Windows entry in that story's backend
  selection.
* The `sun_path` length limit that applies to Unix sockets
  (approximately 104-108 bytes, from research section 11) does not
  apply to named pipes, but the equivalent Windows named-pipe naming
  constraints are checked, since `command-api.md`'s socket discovery
  path (`$XDG_RUNTIME_DIR`/`/tmp` based) does not make sense verbatim
  on Windows; `pathlamp-platform`'s `dirs` module supplies the Windows
  equivalent.
* Out of scope: any Windows-specific UI polish, mouse support beyond
  what already works through crossterm, or fixing anything beyond
  what the smoke test requires — this is explicitly the "no more than
  best-effort" tier.

## Adjusted (2026-10-18, against the code)

**Split on 2026-10-18**: the named pipe is its own story,
[windows-pipe.md](windows-pipe.md). This story is the build, the CI
job and the smoke test of what works on Windows without a terminal of
its own.

* **What exists and is reused.**
  * `pathlamp-platform` compiles on Windows by design: every module
    has a `cfg(windows)` `imp` (`signals.rs`, `tty.rs`, `dirs.rs`,
    `ipc.rs`, `host.rs`, `fs.rs`), most returning
    `io::ErrorKind::Unsupported`; `clipboard.rs` knows `Os::Windows`
    and `clip.exe` (`candidates`, `current_os`), and `is_executable_file`
    has its non-Unix form. `libc` and `signal-hook` are
    `cfg(unix)` dependencies. The rest of the workspace has no
    platform condition (checked: `cfg(unix)` outside the platform crate
    is in tests only, as `#![cfg(unix)]` or on single tests).
  * `pathlamp_term::lifecycle::guard` already treats `Unsupported` from
    `signals::listen` as "nothing to guard"; `suspend::suspend` answers
    `JobControl::Unsupported` ("no job control on this platform") with
    `SuspendError::NoJobControl`, which `term_commands::suspend_error`
    maps to 1004 `term.no_job_control`.
  * Everything of tier D runs on Windows with std alone: `pathlamp
    render`, `pathlamp FILE` when standard output is not a console
    (`render::stdout_is_interactive` uses `IsTerminal`), `pathlamp
    run`, `pathlamp caps`.
* **What the story got wrong or left open.**
  * **There is no viewer on Windows, and the story must not pretend
    one.** `viewer::run` calls `pathlamp_platform::tty::size()` first,
    which is `Unsupported` on Windows, so `pathlamp FILE` on a Windows
    console exits 1 with no message (`main.rs::exit_code` swallows the
    error). Making the viewer run there needs console size, raw mode
    with `ENABLE_VIRTUAL_TERMINAL_INPUT`, byte input from `CONIN$`
    and a resize source other than `SIGWINCH`: too much for best
    effort, and nobody can run it. The story makes the refusal honest:
    `pathlamp FILE` on a console prints one line naming `pathlamp
    render FILE` and `pathlamp serve --headless`, status 1, keyed on
    the `Unsupported` error kind (no `cfg` outside the platform crate);
    the interactive viewer on Windows goes to the backlog (question 9).
    The architecture table's "Windows Terminal" row is then "best
    effort: builds and passes a smoke test", which this is; the
    orchestrator may add "plain output and headless" to the cell.
  * **`term.suspend` is 1006 before it is 1004.** `suspend()` checks
    `state.entered` first; with no viewer, nothing is ever entered on
    Windows, so `pathlamp run term.suspend` and a headless session
    answer 1006 `term.no_terminal`, as everywhere. The 1004 path is the
    platform's: the criterion tests `signals::job_control() ==
    JobControl::Unsupported` and its `refusal()` message on Windows, and
    the mapping to 1004 is already unit-tested platform-free.
  * **The whole suite does not run on Windows**, and the platform table
    does not ask it to. The harness needs `pty_line_discipline`
    (`Unsupported`), `/bin/sh`, signals; many tests are `#![cfg(unix)]`.
    The job runs `cargo build --workspace --all-targets` (everything
    compiles, tests included) and `cargo xtask smoke`, a new sub-task
    that runs the built binary: `pathlamp render README.md`, `pathlamp
    run doc.outline path=README.md`, `pathlamp caps`, and the refusal
    above; windows-pipe adds `serve --headless` and `ctl` to it
    (question 11). The sub-task is portable, so it also runs on Linux
    and macOS in `cargo xtask ci`'s place or beside it, the
    implementer's choice; it does not replace `ci`.
  * **`clip.exe` is on every Windows runner**, so the criterion needs
    no substituted script (a fake `clip.exe` would have to be a
    compiled program): `pathlamp run clip.copy text=hi --set
    clipboard=native` exits 0 on the runner, whose clipboard is
    nobody's; the pure `candidates(Os::Windows) == [clip.exe]` test
    runs everywhere.
  * **Where the job runs is question 1.** GitLab's hosted Windows
    runners (`saas-windows-medium-amd64`, Windows 2022, beta) are
    available on the Free tier, with Visual Studio Build Tools but no
    Rust (checked 2026-10-18): the job installs rustup (`rustup-init`
    or Chocolatey) then runs the two commands; GitHub's
    `windows-latest` has Rust. Like macOS, the cross-check from Linux
    goes ahead without the decision: `cargo check --workspace
    --all-targets --target x86_64-pc-windows-msvc` in the `linux-glibc`
    job, the target in `rust-toolchain.toml` (question 2).
  * The "`sun_path` limit does not apply to named pipes" and the
    `dirs` note move to windows-pipe.
* **Files touched:** `crates/pathlamp/src/main.rs` (the refusal
  message on `Unsupported`), `xtask/src/main.rs` and a new
  `xtask/src/smoke.rs`, `.gitlab-ci.yml` (the cross-check step; the
  Windows job if GitLab) or `.github/workflows/platforms.yml`,
  `rust-toolchain.toml`, `crates/pathlamp-platform/src/signals.rs`
  (a Windows-side test), `crates/pathlamp/tests/viewer.rs` or a new
  test for the refusal (runs on Linux by faking nothing: the message
  is tested through a unit of the mapping), `plan/backlog.md` (the
  Windows viewer).
* **Split roles:** none.
* **Points 5 → 4**: the pipe left; the viewer refusal and the smoke
  sub-task came in.
* **Model:** sonnet.

## Adjusted for GitHub (2026-12-13)

* The repository and CI moved to GitHub (P93 in `docs/decisions.md`,
  release 2's [github-move](../../release/milestone-2-packaging/github-move.md)),
  so question 1 is answered: the `windows` job of
  `.github/workflows/ci.yml` runs on `windows-latest`, which has
  rustup. github-move made it run the whole `cargo xtask ci`, as the
  other platforms do; this story adds `cargo xtask smoke` to it, and
  if the whole suite cannot be made to pass on Windows within the
  points, the job runs the build and the smoke this story names
  (decided at the adjustment before dispatch).
* The cross-check step goes into the workflow's `linux-glibc` job.
  Where the section above names the earlier CI file or
  `.github/workflows/platforms.yml`, read `.github/workflows/ci.yml`.

## Adjusted (2026-12-14, against the code)

* **Decided at this adjustment** (question 11): the `windows` job runs
  `cargo build --workspace --all-targets` and `cargo xtask smoke`, not
  `cargo xtask ci`; its `continue-on-error` goes once both pass there.
  GitHub's run of 2026-12-13 (108 failing executables, sorted in
  [notes](notes.md)) shows the whole suite is far outside 4 points.
* **Nothing of the story exists yet**: no cross-check step, no
  `smoke` sub-task (`xtask/src/main.rs` has `mux-smoke` only), no
  refusal in `crates/pathlamp/src/main.rs`.
* `xtask/tests/workflow.rs`'s
  `the_native_jobs_run_the_full_suite_on_arm64_linux_macos_and_windows`
  requires the windows job to end in `cargo xtask ci`: the story
  changes that test (a red step: the windows job ends in `cargo xtask
  smoke` and builds all targets; linux-glibc has the cross-check).
* **The cross-check and C:** the default build compiles the
  tree-sitter grammars (C, `cc`); `cargo check --target
  x86_64-pc-windows-msvc` runs their build scripts and may need a
  Windows C compiler. If so, the cross-check uses
  `--no-default-features` and says why in the workflow comment; do not
  add a C toolchain. The target in `rust-toolchain.toml` makes rustup
  download that target's standard library (a development tool, not
  pathlamp downloading anything).
* The `windows` job's `jq` and `cargo-deny` steps were for
  `cargo xtask ci`; drop the ones `build` and `smoke` do not need.

## Acceptance criteria

- [x] The Linux CI job type-checks the workspace for Windows:
      `cargo check --workspace --all-targets --target
      x86_64-pc-windows-msvc`, the target listed in
      `rust-toolchain.toml`; it passes.
- [x] The Windows CI job (`windows` in `.github/workflows/ci.yml`) runs
      `cargo build --workspace --all-targets` and `cargo xtask smoke`
      and passes, with no Windows-specific manual step beyond
      installing the Rust toolchain.
- [x] `cargo xtask smoke` runs the built binary without a terminal:
      `pathlamp render README.md` prints the rendering, `pathlamp run
      doc.outline path=README.md` prints the outline, `pathlamp caps`
      prints the capabilities; each exits 0. It passes on Linux too.
- [x] `pathlamp FILE` on a Windows console exits 1 with one line on
      standard error that names `pathlamp render FILE` and `pathlamp
      serve --headless`, never silently; `pathlamp FILE | more` renders
      plain. The message is produced from the `Unsupported` error kind,
      with no platform condition outside `pathlamp-platform`.
- [x] On Windows `signals::job_control()` is `JobControl::Unsupported`
      with the refusal "no job control on this platform", verified by a
      Windows-side test, and `term.suspend` with no terminal entered is
      1006 `term.no_terminal` there as everywhere (the 1004 mapping is
      unit-tested platform-free).
- [x] `pathlamp run clip.copy text=hi --set clipboard=native` on the
      Windows runner exits 0, having run `clip.exe`; the pure test that
      `candidates(Os::Windows)` is `clip.exe` alone runs on every
      platform.

## Execution notes

* **Crates:** pathlamp (the refusal), pathlamp-platform (signals,
  clipboard), xtask (`smoke`).
* **Commands:** term.suspend (Windows: 1006 with no terminal, 1004
  from the platform's job control), clip.copy (clip.exe backend, in
  place since term 3).
* **Depends on:** term/milestone-1 (lifecycle, suspend), term/milestone-3
  (native-clipboard); release 2's github-move (the Windows job).
* **Model:** sonnet.

## As built

* **The cross-check is `cargo check --workspace --all-targets
  --no-default-features --target x86_64-pc-windows-msvc`**, a step of
  the `linux-glibc` job (after `cargo xtask ci`). With the default
  features it fails locally in the grammars' build scripts
  (`cc-rs: failed to find tool "lib.exe"`), as the adjustment foresaw;
  without them it passes (7.8 s). No C toolchain is added. The target is
  in `rust-toolchain.toml`. `cargo xtask ci` already has `windows-lint`
  (clippy for `x86_64-pc-windows-gnu`, also without default features,
  skipped where that target is not installed); the new step is the
  `msvc` target the story names, which is what the Windows runner builds.
* **`cargo xtask smoke`** (`xtask/src/smoke.rs`) runs the binary
  (`--bin`, or a fresh debug build) in the repository root with no
  terminal on standard input: `render README.md`, `run doc.outline
  path=README.md`, `caps`, each exit 0 with a word of its output. On
  Windows it adds `run clip.copy text=hi --set clipboard=native` (exit
  0, running `clip.exe`) and `run term.suspend` (exit 1, 1006). It is
  not in `ci`'s order. Besides the Windows job it runs in `linux-glibc`
  after `ci` (so the portable sub-task passes on Linux in CI); the two
  extra steps made `container.rs`'s tests for that job change.
* **The Windows job** builds `cargo build --workspace --all-targets`
  (default features, MSVC on the runner compiles the grammars), runs
  `cargo test -p pathlamp-platform --lib windows_has_no_job_control`
  (the Windows-side signals test) and ends with `cargo xtask smoke`.
  `jq` and `cargo-deny` steps are gone. `continue-on-error` stays, its
  comment saying until it has passed on GitHub.
* **The refusal**: `refuse_unsupported_viewer` in
  `crates/pathlamp/src/main.rs` turns an `Unsupported` error from
  `viewer::run` into one line on stderr and status 1; no `cfg`.
  `pathlamp FILE | more` already rendered plain.
* **Not provable on Linux**: the Windows job passing, `clip.exe`
  running, and `windows_has_no_job_control` (it is `#[cfg(windows)]`;
  type-checked with the `msvc` cross-check). The pure test that
  `candidates(Os::Windows)` is `clip.exe` alone already existed
  (`crates/pathlamp-platform/tests/clipboard_native.rs`).
* **Contracts**: none changed. The architecture table's Windows cell
  could say "plain output and headless" (the story allows the
  orchestrator to add it).

**Passed on GitHub (run 49359144239, 2026-12-14):** the `windows` job
(build, the job-control test, `cargo xtask smoke` with `clip.exe` and
`term.suspend`) passed; its `continue-on-error` is removed, and
`xtask/tests/workflow.rs` now requires that.
