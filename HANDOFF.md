# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session; never
append to it. Keep it under 120 lines. What a session did goes to
`plan/journal.md` as one dated entry, newest first, and leaves this
file. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-16, evening. `main` is far ahead of `origin`; the
full suite passed on `main` at b70791ec (668 of 668); since then only
stories that passed `ci --affected` (tests only) were merged.

## Now

* **GitHub.** Andreas switched `gh` back to `andreaskalin` at about
  19:20. CI run 49870571942 (`ci-main`: today's `main` with `origin`'s
  workflow, so its Linux jobs fail the workflow tests by design) —
  Windows green (smoke incl. rename and the server check), mux smoke
  green; its macOS job failed at clippy (an import unused only on
  macOS, fixed). **Read run 49877365386's macOS job** (started 19:53,
  the same state plus the fix) and tick what it confirms. Earlier he
  had switched to `andreaskalin-rs` at about 09:20 (day job). Check
  `gh api user -q .login` is `andreaskalin` before every `gh` call.
  Pushing: the `github-private` ssh key is not in the agent; an HTTPS
  push as `andreaskalin` works but its token has no `workflow` scope,
  so `main` (which changes `.github/workflows/ci.yml`) can only be
  pushed by Andreas, or after `ssh-add`, or after
  `gh auth refresh -h github.com -s workflow`. CI-only branches
  (`ci-main`, `ci-windows-pipe`, `ci-changes-on-macos`) carry
  `origin`'s workflow; delete them after the push.
* **Merged, waiting for CI to tick** (macOS job or Windows job):
  release 2 unwatched-on-macos, socket-at-lock-file-macos; term 5
  macos-clipboard-tests, macos-short-temp-paths, macos-kill-group,
  macos-format-budget, macos-pty-harness, windows-pipe and
  windows-session-rename (their `ipc_pipe` tests need the workflow
  step pushed; red proof: a CI run of commit abcb613e with that step). Then term 5 macos's last criteria (the job green,
  `continue-on-error` removed, the `Cargo.toml` #839 comment).
* **Mutant-test stories, all merged, waiting for a rerun to tick:**
  code 6 data-check-mutants (JSON and XML survivors; equivalents in
  the story) and core-mutants; ext 3 ext-3-mutants (first part: ext
  and rpc; the other five crates' survivors are added to it). Each
  ticks after `cargo mutants --iterate` on its crates shows only the
  listed equivalents. No bug found by any of them.
* **Mutants still to run (daytime only):** code 6 `pathlamp-tui`
  (stopped 19:25, partial results in
  `untracked/mutants-2026-12-15-code6/out-c6-pathlamp-tui`; its 17
  survivors are core-mutants' second part: 8 killed, 4 equivalent, 5
  open — `follow` needs a test that changes the file under the loop); ext 3
  `pathlamp-platform`, `-term`, `-core`, `-tui`, `pathlamp`
  (`untracked/mutants-2026-12-16-ext3/run.sh`, it skips finished
  crates only by `--iterate`: edit the crate list). Before a rerun:
  read memory "mutants-iterate-pitfalls" (timeouts are retested; a
  killed run leaves an empty `mutants.out`). Watch per-crate progress
  with a monitor, not the script's end.

## Next

1. Andreas's push (above), then one CI run of `main`: tick the stories
   it confirms; new macOS or Windows failures become stories.
2. Finish the three mutant-test stories; the rest of the mutants runs;
   then code 6 and ext 3 wait only on his demos.
3. Release 2's other stories wait for Andreas (he said "later").
4. Weekly stress next due 2026-12-23; the day's opus review each day.

## Waiting on Andreas

* **Push and CI** (above): the account, the key or the `workflow`
  scope.
* **Demos, when he has time** (not today): code 3 and git 2
  (`untracked/demos-2026-12-11.md`), code 6
  (`untracked/demos-2026-12-14.md`), ext 3
  (`untracked/demos-2026-12-16.md`). The ext 3 findings of 12-15 (the
  selection lost after `user.send_panes`; two blank lines before
  `path:line`) still want his call.
* **A list's cursor moves by screen row**, so in a results list whose
  entries wrap (long paths) `j` moves within an entry (found by
  macos-pty-harness). Should lists move by entry? Not filed.
* **Release 2's rest, "later":** Windows opener stories,
  record-view-scroll keys, release builds' questions, publishing.
* **Remind him later:** README "made with AI"; copyright holder
  (himself or Ctrlmeta AB) before the first publish.
* **Decided today (P100, P101, code 6 question 14):** two TDD loops and
  two agents; FSEvents on macOS; invalid XML opens like JSON. Markdown
  line numbers: backlog, after 0.3 (his rule: complete 0.2 and 0.3
  before features).

## How to verify on this machine

* Run cargo and tests as `nice -n 15 taskset -c 0-7,10-31`. CPUs 8
  and 9 are likely faulty. While stress runs (it pins CPU 0), use
  `taskset -c 1-7,10-31`.
* At most two or three story worktrees (keep 60 GB free).
* Agents never run `cargo xtask ci`, `red`, `stress` or `cargo
  mutants`; the orchestrator runs `ci --affected` and `red` per story.
* Split roles for every story with behaviour (P100): test writer,
  `xtask red`, implementer; check `git diff <last red>..HEAD` on the
  writer's tests. The orchestrator may fix test hygiene in them
  (lints, a wrong premise), noted in the story's as-built.
* Merge `main` into a story branch, never rebase; explicit paths,
  never `git commit -a`. After editing `ci.yml`, run
  `cargo test -p xtask --test workflow`.
* Kill by PID only; never SIGSTOP a background job's top process; no
  stress, soak or mutants runs overnight.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  each milestone's `notes.md`. Decisions: `docs/decisions.md` (next
  P102). History: `plan/journal.md`. Method: `docs/execution-guide.md`.
* Time measurement: `untracked/time-use-2026-12-15.md` (both days).
