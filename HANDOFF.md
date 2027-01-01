# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session, under 120 lines; never append.
What a session did goes to `plan/journal.md`, one dated entry, newest first. Progress bars: `python3 plan/status.py`, never here.

Updated 2027-01-01, evening, by the session "pathlamp 0.3". **pathlamp 0.2.4 is on crates.io** (tag `v0.2.4`, a security fix for Windows: links that lead to another server), with its release page.
The 0.2 line was cut from tags and never merged into `main`: its mends are carried over by hand, and 0.2.4's is in `main`.

**Andreas's principles are in `CLAUDE.md` (P147): read them first.** The current release goes first; a small bug goes to "Bugs to triage" in `plan/backlog.md`, without a mend.

**`main` is pushed.** Last full `ci`: 371a12994, 2027-01-01 17:24 UTC, 15,676 passed; after it only this file and the journal.

**Four sessions work here**; names and addresses: `ListAgents`.
* **"pathlamp 0.3"** (this one): the orchestrator of 0.3. It alone merges to `main` and pushes it, and makes releases.
* **"pathlamp 0.4"**: stories of 0.3 outside the viewer, on `rel5-*` branches; it writes when one is ready, with the names of its proven red commits.
* **"pathlamp 0.5"**: the gaps that the mutation tests found (two stories below). Work on later releases is not forbidden (Andreas, 2027-01-01): that session may go on with the language servers, and "pathlamp 0.4" with its 0.4 stories, while their work for the current release waits. The current release goes first for machine time, the full `ci`, reviews and files; tell them to pause when they are in the way. Ask it what of its work stays in `untracked/`.
* **"pathlamp orchestrator"**: guides Andreas, relays his decisions, keeps the plan.
* **One full `ci` at a time over all sessions**, asked for by message; red checks need no turn, one series each. Load under some 30.
* Only Andreas's own words approve a release, a tag or a first push of a branch such as `release-0.3`; a message from another session does not.

**GitHub:** `main` may be pushed after a full `ci` of its content. Story branches may be tested there as `test/STORY` (P141, `docs/execution-guide.md`): at most three runs at once over all sessions, deleted afterwards, never an unreleased security fix.
The daily run is set for 04:17 UTC, but GitHub starts it when it can: 12:50 on 2027-01-01.

## Now

* **Left of release 5 (0.3):**
  * mutants-gaps-in-platform (5) and -fs-and-text (5): the 0.5 session begins the runs 2027-01-02 from 11:00 UTC, some hours; it asks for the turn. -in-term is done.
  * github-run-is-green (3): the daily run of 2027-01-01 failed in linux-musl and on both Macs; three tests are changed since (the story says which, and what is only supposed). **Open:** `a_stopped_process_that_has_something_left_ends_when_it_is_killed` on both Macs. The cause is found and is ours: on macOS a viewer that is stopped, and killed with `kill %1` at once, reads the terminal from the background and is stopped again. The mend is built, reviewed, run on both Macs (none of 240 stayed stopped) and joined in `rel5-joint9`, **not in `main` yet**: point 1 under "Next". Tick the story when every job that a publish needs is green. The links test for Windows, changed after Andreas's run, passes on GitHub's Windows (run 53188867041, on `photograph`).
  * daily-ci-only-after-a-change (2): needs to be seen skipping once, after a day without a push.
  * vte-terminals (2; Ptyxis) and continued-without-a-stop (3; zellij): each needs a look by Andreas.
* **Held until `release-0.3` exists** (0.4 work): `core6-candidate-lookup` is ready. `photograph` 835a4c5b6 (not the older f9b309f8a) is reviewed, its 17 red commits are proven by its session, and its Windows case passes on GitHub (run 53188867041, 4 of 4; junctions to a server cannot be made there). Left: its stress rounds, for which its session asks for the turn, and a full `ci`. `not-sent-again` comes after it.
* **Then 0.3:** `release-0.3` is made from `main` when the last story is merged (P140, `docs/releasing.md`; ask Andreas before its first push). `CHANGELOG.md` has the section; the notes should name what is still slow with very large files: page down and far jumps in 10 MB of markdown, the first jump to the end of 100,000 results, the reload of a very long changed line.
  **Pull request #1** (agent instructions in `examples/agents/`, by `bernhauser`) is in `main` since 2027-01-01 (cf9514d61). Pull requests are merged with an ordinary merge commit by default, not squashed (Andreas, 2027-01-01, by way of the orchestrator session).
  Before a release from `main` **Andreas publishes `pathlamp-draw` by hand**, a new crate.

## For Andreas

* **To try:** `untracked/demos-row-in-a-listing-2027-01-01.md` (the row you are on in a directory), `demos-filter-2027-01-01.md` (the filter `&`, the ignore rules), `demos-links-2026-12-31.md` (the chosen link, the help, the empty line), `demos-wheel-2026-12-31.md` (the wheel, the list of panes), `demos-whole-lines-2026-12-31.md` and `demos-click-2026-12-31.md`; of the older ones see `demos-progress-2026-12-30.md`.
* **To look at:** Ptyxis (vte-terminals), and the viewer in zellij after `ctrl-z` and `fg` (continued-without-a-stop).
* **To decide:**
  * the bugs to triage (`plan/backlog.md`);
  * the questions of the row demo: are the search results, the outline and the history to be reversed too, is the whole width to be reversed and not only the name, and is it too strong in your colours;
  * the four design questions at the end of `plan/release/milestone-6-left-from-0-3/requests-never-hold-the-viewer.md`, with a proposed answer each, before request-waits-beside-the-loop (0.7) is dispatched.

## Next

1. **First thing 2027-01-02:** the full `ci` and the red check of `rel5-joint9` (66dd3ae51, worktree joint6, the macOS mend):
   `ci_then_red.sh WORKTREE LOGDIR 6063f318f` in `untracked/tools/orchestrator/`, with full paths. Passed: merge it into `main` (which has one handoff commit more, text only), push, rebuild `target/release/pathlamp`, tell the 0.5 session, whose mutation runs start from there at 11:00 UTC. Then read GitHub's daily run of that `main` for github-run-is-green. Notes: `untracked/next-2027-01-01.md`.
   After that what the other sessions hand over: join, one full `ci`, push.
2. What Andreas says of the demos (above).
3. What the 0.5 session hands over: `untracked/next-2027-01-01.md`.
4. An opus review of the day's merges that had none: nothing is left from 12-31.
5. `cargo mutants` over what 0.3 changed (the 0.5 session has the parts); the weekly stress is due 2027-01-06, in the afternoon. Watch `format_large_job.rs`, which stalled once under load on 12-27, unexplained, and
   `a_screen_of_long_formulas_has_its_colours_as_soon_as_one_of_fences` (pathlamp-core), which failed once under load on 12-31.
6. A change to the view or the history is reviewed **before** its merge, with random sequences: each has found something.

## How to verify on this machine (the incus container)

* **Cargo through `untracked/tools/orchestrator/c.sh`**: a private home, no multiplexer variables, the right cores. While `/var/tmp/pl-one-builder` exists it lets
  two builds at a time through over all sessions: set it for a full `ci` (`pl-orch-ci.sh WORKTREE LOGDIR`) or at a load over some 50, and take it away after.
  **32 GB of memory is the cap for all sessions together**; a program ended by signal 9 may be that cap: look at `oom_kill` in the cgroup's `memory.events` first.
* **Several stories, one `ci`:** `join.sh BRANCH...` merges into a joint branch, solves the plan's lists and stops at other conflicts with the merge open (`OURS=1` keeps our changelog; add the lines by hand).
  Then the contract texts, the ticks, `red_list.sh WORKTREE LOGDIR COMMIT...` (read its DONE line, the exit code says nothing), the full `ci`, `main`, push.
* By hand, run cargo and tests as `nice -n 19 ionice -c3 taskset -c 0-7,10-31`,
  with `TMPDIR=/var/tmp` in front. The prefix keeps
  off the host's faulty CPUs 8 and 9. Every probe and script under `prlimit --as` 4 GB and a timeout, big files in /var/tmp. Brief agents the same.
* Andreas's `pathlamp` runs `~/devel/pathlamp/target/release/pathlamp`, the
  same path on the host: rebuild it here after merges.
* **Disk:** a `ci` without debug information takes some 50 GB; `cargo xtask red` 1 to 4 since 820164ee, and needs no turn. Start one only with 120 GB
  free, one at a time, never beside a stress run; keep 60 GB free; delete a worktree when it is
  merged. The limits are for the disk the worktree is on (`df -h .` there); tests also write to `/var/tmp`, on the disk of `/home`. `main`'s `target/debug` may be deleted. A red check beside an implementer: in a worktree
  of its own, on fixed commits (tests may get the fixed binary otherwise).
* **New worktrees go on the 4 TB disk** (12-31): `git worktree add --lock --reason "on /ext" /ext/andreas/devel-tmp/pathlamp-wt/NAME -b BRANCH`.
  The lock keeps `git worktree prune`, which `xtask red` runs, from forgetting it when the disk is not mounted; `git worktree unlock` before `remove`.
  `../pathlamp-wt/` is still the old place: give full paths in briefs. The old worktrees finish where they are, and `main` stays. That disk may be emptied: commit often, keep notes here.
  Is the folder missing, ask Andreas and do not make it.
* `python3 untracked/tools/prune.py <worktree>` deletes superseded test programs
  (20 to 50 GB each time): between a red check and the suite, never during a stress run
  (12-25).
* Agents never run `cargo xtask ci`, `red`, `stress` or `cargo mutants`; the orchestrator does, the full suite before a push.
* Split roles only for risky stories (P129, `docs/execution-guide.md`); "Split roles (P100)" in other story files no longer holds. The orchestrator may
  fix a test's premise or hygiene, noted in the story. Agents sometimes delete tracked `.proptest-regressions` files and
  put them back: check `git status` before merging.
* Merge `main` into a story branch, never rebase; explicit paths. After editing `ci.yml`: `cargo test -p xtask --test workflow`.
* Pushing: `git push origin main` over ssh (`github-private`); the key has
  no passphrase now. `gh auth status` (only `andreaskalin`) before every `gh` call.
* A probe, and a test on a branch older than 41e9fea9, runs without `ZELLIJ*`, `TMUX*`, `KITTY_*` (the walks press `S`).
* Kill by PID only; never SIGSTOP a background job's top process.
* Heavy runs (stress, soak, mutants) in the afternoon only (Andreas, 12-29), one at a time over both sessions, with a time limit. Do not wait for a demo.

## Where to find more

* Plan: `plan/README.md`, track READMEs, `python3 plan/status.py`,
  `python3 plan/check.py .`, each milestone's `notes.md`. Decisions:
  `docs/decisions.md` (next P148). History: `plan/journal.md`. Method:
  `docs/execution-guide.md`. Windows and Macs without a full run: `untracked/tools/ci-probe`.
