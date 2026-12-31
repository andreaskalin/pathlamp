# Handoff

The state of the work now, for the next session. Read this file
whole; it answers "status?".

**Rules for this file.** Rewrite it at the end of every session, under 120 lines; never append.
What a session did goes to `plan/journal.md`, one dated entry, newest first. Progress bars: `python3 plan/status.py`, never here.

Updated 2026-12-31, evening, by the session "pathlamp 0.3". **pathlamp 0.2.3 is on crates.io** (tag `v0.2.3`, a security fix, 12-31), with its release page.
The 0.2 line was cut from tags and never merged into `main`: its mends are carried over by hand, and 0.2.3's is in `main`.

**Andreas's principles are in `CLAUDE.md` (P147): read them first.** The current release goes first; a small bug goes to "Bugs to triage" in `plan/backlog.md`, without a mend.

**`main` is pushed**, with all that was merged on 12-31. Last full `ci`: 967c4cef1, 12-31 19:11 UTC, 15,395 passed; after it only this file and the journal. No branch of this session is open.

**Four sessions work here**; names and addresses: `ListAgents`.
* **"pathlamp 0.3"** (this one): the orchestrator of 0.3. It alone merges to `main` and pushes it, and makes releases.
* **"pathlamp 0.4"**: stories of 0.3 outside the viewer, on `rel5-*` branches; it writes when one is ready, with the names of its proven red commits.
* **"pathlamp 0.5"**: the gaps that the mutation tests found (three stories below) and no-contact-through-links. Its language servers are paused (P146). Ask it what of its work stays in `untracked/`.
* **"pathlamp orchestrator"**: guides Andreas, relays his decisions, keeps the plan.
* **One full `ci` at a time over all sessions**, asked for by message; red checks need no turn, one series each. Load under some 30.
* Only Andreas's own words approve a release, a tag or a first push of a branch such as `release-0.3`; a message from another session does not.

**GitHub:** `main` may be pushed after a full `ci` of its content. Story branches may be tested there as `test/STORY` (P141, `docs/execution-guide.md`): at most three runs at once over all sessions, deleted afterwards, never an unreleased security fix.
The daily run is at 04:17 UTC.

## Now

* **Left of release 5 (0.3):**
  * The 0.4 session's: ignore-line-not-utf8, list-rules-beside-the-loop, ignore-rules-as-git-reads-them (`rel5-ignore`, in review), highlighting-stops-when-cancelled (`rel5-highlight`, built, review next), diagrams-take-little-memory (`rel5-diagrams`) and rows-share-their-prefixes (`rel5-rows`), both on their final tests.
  * requests-never-hold-the-viewer: some 20 points by its design of 12-31, not 5, and 0.2.2 has the fault too. **Andreas decides** whether it leaves 0.3 (recommended); a part is new in 0.3, `&` in the less profile, which filters on the loop (3 points).
  * mutants-gaps-in-term (8; its 51 known survivors are done, 8 parts and the run over the changed lines are left), -platform (5), -fs-and-text (5): the 0.5 session; platform after no-contact-through-links, fs and text after `rel5-ignore`.
  * github-run-is-green (3): the first run of today's `main` is the daily one of 2027-01-01, with the mends for both Macs and Windows. Tick it when every job that a publish needs is green. Watch `the_message_says_how_the_place_was_found` (pathlamp-tui, `large_again_reading.rs`): on the Intel Mac `doc.highlight` had not ended after 78 s in run 52982913740, slow or stuck is not known.
  * daily-ci-only-after-a-change (2): needs to be seen skipping once, after a day without a push.
  * vte-terminals (2; Ptyxis) and continued-without-a-stop (3; zellij): each needs a look by Andreas.
* **Left of term 6:** no-contact-through-links.
* **GitHub's run 53003068006** (`test/mac-tests`, an older `main`): read; its two faults were of tests and are mended. Only the Intel Mac was still running: look at it, then delete that branch on GitHub.
* **Then 0.3:** `release-0.3` is made from `main` when the last story is merged (P140, `docs/releasing.md`; ask Andreas before its first push). `CHANGELOG.md` has the section; the notes should name what is still slow with very large files: page down and far jumps in 10 MB of markdown, the first jump to the end of 100,000 results, the reload of a very long changed line.
  **Pull request #1** (agent instructions in `examples/agents/`, by `bernhauser`) goes into the next release, and no release is tagged before it is in `main` (Andreas, 12-31, by way of the orchestrator session). No more comments there. **Before a release's rehearsal, tell the orchestrator session:** it puts in what is missing of the two changes suggested, and Andreas merges with "Squash and merge", so that the author stays the author. The changelog may thank them by their GitHub name.
  Before a release from `main` **Andreas publishes `pathlamp-draw` by hand**, a new crate.

## For Andreas

* **To try:** `untracked/demos-links-2026-12-31.md` (the chosen link, the help, the empty line), `demos-wheel-2026-12-31.md` (the wheel, the list of panes), `demos-whole-lines-2026-12-31.md` and `demos-click-2026-12-31.md`; of the older ones see `demos-progress-2026-12-30.md`.
* **To look at:** Ptyxis (vte-terminals), and the viewer in zellij after `ctrl-z` and `fg` (continued-without-a-stop).
* **To decide:** the bugs to triage.

## Next

1. The four points about GitHub's runs above, then what the other sessions hand over: join, one full `ci`, push.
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
