# Notes of milestone 6: diagrams, mathematics and images

## Where the work is

Written so that a fresh session can go on from here.

**Who.** Two sessions work: the one of release 5 ("Crates.io publish rate limits": `HANDOFF.md`, the
journal, security mends; it alone pushes `main`), and this one, 0.4. "Pathlamp session orchestration" has stepped back until the
next release: questions go to Andreas directly. The two tell each other when a `ci` begins and ends.

**Done and on `main`:** drawing-study, diagram-text-crate, picture-capability,
picture-output (not called by the viewer yet), mermaid-diagrams,
markdown-as-written, format-choice-kept, diagram-arrows, mermaid-copy,
mermaid-source, markdown-source-colours, formulas-in-the-model,
tex-colours, tex-colours-in-render. In release 5, by this session: parser-panic-ends-nothing,
red-builds-what-it-runs, deep-line-costs-little.

**Limits on the machine** (agreed with the orchestrating session): at most two agents that build at a time, each with
`-j 6`, 6 test threads and one cargo command at a time; nothing heavy while anybody's full `ci` runs; no conclusion
from a test of time under load; a paused worktree keeps no build folder. A red check needs no turn any more.

**Published 2026-12-28, 07:50 UTC in 0.2.2:** what this session did for the patch (tip `4a557bd4`, in the tag `v0.2.2`; its branch and worktree are removed). A document whose tables miss more than 500,000 cells is
shown whole as its source, with a notice: a longer mend that kept the table as a paragraph lost cells once and
was given up for less code. At most 16 marks on a line, two columns of indent counting as one. `red` 16 of 16,
two opus reviews ("join it"), all 73 hostile files end under 8 GB (3.9 GB at most, for 1 MB). `622897a6` and
`ef158adb` do not compile alone, and `0337c3f0` has a failing test. Left alone there: a link definition, `---` and a
table without empty lines between lose cells in 0.2.x, not in `main`.

**Merged 2026-12-27, 15:55 UTC: deep-line-costs-little and tex-colours-in-render** (`76023a67`; `ci` 12,671 passed).

**Merged 2026-12-27, 19:53 UTC: pictures-in-the-viewer** (`ci` 12,876 passed; stress ten rounds of the tests it touches). **Next: room-for-pictures.** kitty and zellij were not looked at after the
last mends: do it with the first formula. A stress run of all tests of core, tui and the binary on one CPU takes far more than 10 minutes a round: name the tests with `--test`.

**Memory** (2026-12-27): a generator of a review's fuzz grew without a bound and froze all of Andreas's terminals. Every probe, fuzz and generator, Python too, runs under
`prlimit --as=4000000000` and `timeout` from its first run, one at a time, and bounds a text while it builds it; large files in /var/tmp (/tmp is memory); nothing heavy starts
while `some avg60` in /proc/pressure/memory is 5 or more. It belongs in every brief.

**Merged 2026-12-27, 21:09 UTC: formula-svg** (`ci` 12,978 passed). The guard is an allowlist and held in two fuzz runs. If it ever fails: draw in a process of its own with limits on memory and time (a contract change).
Fuzz programs: `untracked/tools/formula-fuzz`.

**Merged 2026-12-27, 22:48 UTC: room-for-pictures** (`ci` 13,096 passed). The review's probes: `untracked/review-probes-rooms`.

**Merged 2026-12-28, 00:49 UTC: formula-bitmaps** (`ci` 13,244 passed; ten stress rounds). The review's probes: `untracked/review-probes-bitmaps`.

**Merged 2026-12-28, 02:15 UTC: mathematics** (`ci` 13,306 passed; ten stress rounds). The review's probes: `untracked/review-probes-mathematics`; a demo waits for Andreas.

**Merged 2026-12-28, 04:12 UTC: formula-in-a-paragraph** (`ci` 13,411 passed; five stress rounds). The review's probes: `untracked/review-probes-paragraph`. The slowness it measured with thousands of formulas is a new story, many-formulas-stop-nothing.

**Merged 2026-12-28, 07:16 UTC: room-in-a-line** (`ci` 13,601 passed; no stress run needed). The review's probes: `untracked/review-probes-line`.

**Merged 2026-12-28, 09:09 UTC: inline-formulas** (`ci` 13,715 passed; five stress rounds). The review's probes and a page of mathematics: `untracked/review-probes-inline`.
Asked of Andreas in the demo (`untracked/demos-pictures-2026-12-28.md`, section 6): raised formulas, tiny limits of sums, a lone `x` made up to 5 % smaller to save a cell, the underline of a selected one, an underline for one in a link.

**Merged 2026-12-28, 12:00 UTC: text-beside-a-formula-has-its-row** (`ci` 13,773 passed; no stress run needed). The review's probes: `untracked/review-probes-beside`.

**Merged 2026-12-28, 14:20 UTC: many-formulas-stop-nothing** (`ci` 13,821 passed; five stress rounds). The review's probes: `untracked/review-probes-many`; the study: `untracked/study-many-formulas`.

**Merged 2026-12-28, by the release 5 session with its own (1273c877): formula-under-a-box-in-a-quote and task-has-its-own-indent** (`ci` 13,931 passed). The review's probes: `untracked/review-probes-task`.

**Merged 2026-12-28, 18:14 UTC (4cea5b6f): long-paragraph-few-layouts and screen-full-of-pictures**, with formatting-word-on-the-status-line of release 5 (`ci` 14,071 passed; three stress rounds on one CPU, 415 tests a round, passed). The reviews' probes: `untracked/review-probes-long`, `untracked/review-probes-screen`.

**Where it is, 2026-12-29, 16:50 UTC** (the machine is shut down at 20:00 UTC that day). `../pathlamp-wt/red` is this session's worktree for red checks.
**To begin with:**
* **Merged 2026-12-29: which-image-may-open** (e5f816af). The review's probes: `untracked/review-probes-which-image`.
* **Merged 2026-12-29: image-without-a-picture and image-bitmap** (4bfeb476). The probes: `untracked/review-probes-image-text`, `untracked/review-probes-image-bitmap`.
* **Merged 2026-12-29: images-in-the-core, search-in-a-selection-below-a-definition, drawings-on-again-after-a-reload and cursor-taken-up-is-on-the-screen** (ab7508096; `ci --affected` 14,324 passed). The probes: `untracked/review-probes-image-core`, `untracked/review-probes-search-marks`. No release before images-in-the-terminal is done: docs/configuration.md says already what it shows.
* **Merged 2026-12-30: images-in-the-terminal and enter-on-an-image-says-what-it-is** (`ci --affected` 14,734 passed, five stress rounds). The probes: `untracked/review-probes-image-view`. A demo waits for Andreas: section 9 of `untracked/demos-pictures-2026-12-28.md`.
* **In work: changed-image-drawn-again** (5 points, opus), branch and worktree `changed-image`, 2b32bfb24. Done: three looks by a reviewer ("join it"; probes in `untracked/review-probes-changed-image`), `red` proven, 40 crowded runs, `ci --affected` (14,836 passed). Left: five stress rounds, 2026-12-31 from 12:00 UTC, agreed with the 0.3 session, which then runs no `ci` or red check and keeps its builder to cores 1-7 and 10-15. **To be started by hand** in the new session, for the machine was shut down: `bash untracked/milestone-6-scripts/stress-images.sh /home/andreas/devel/pathlamp-wt/changed-image changed-image 2026-12-31`, in the background; it waits for 12:00 UTC itself, and builds first, since the build folder is removed. Then the merge, "As built" and a demo (save an image while its document is open).
  Known limits, for "As built": a file exchanged for one of the same length and time within a second of the watch is not seen; saves with pauses over 300 ms show text in between; after `job.cancel` during a look the old picture or the text stays until the next change; names in another case on file systems without case may miss changes (not tried); if the thread of the watch cannot start nothing is watched; a directory that is away for more than a minute, or is moved with the one it is in, needs a reload; the directory tests with the system's watcher run on Linux only.
* **In work: photograph-comes-while-scrolling** (5 points, opus), branch and worktree `photograph`, 7cfc129c2, made from `changed-image` with `main` of 2026-12-30 in it, so it is merged after that one. Built, and all six red commits proven; looked at in kitty and zellij (`demo-images.sh`): no seam, nothing left behind. A fresh review says "join it" (2026-12-30; 1,200 walks against the model of a terminal, no fault on the screen, nothing left behind; `untracked/review-probes-photograph/findings.md`). Left:
  1. Decided 2026-12-31 by the orchestrator: the criterion "no key waits longer than before" is limited to lines of 1 MB/s or faster, and the guide says so. Scrolling a photograph that is there, in 80 pieces, costs 8.7 KB a key, in one piece 0.2 KB: 87 ms a key at 100 KB/s (was 2), 427 ms at 20 KB/s (was 11). On such a line the photograph itself takes over a minute to come.
  2. Tests for mutations that survive: the pause that a frame must not prolong for pieces (two cuts in a row before the first piece, `Engine::frame`); unseen pieces of a placed picture deleted over the limit (then it probably sends in a circle); the check that pieces are whole cells; a piece of a picture that is gone is not sent on.
  3. A picture in one piece of 74 KB that is before the photograph holds it back while a key comes every 90 ms at 1 MB/s. Accepted 2026-12-31 as a known limit, for "As built": it comes when the keys pause.
  4. Not reviewed: extreme sizes in `common`, the CPU time of a frame, and by trying: reload, changed file, theme and search in the viewer.
  5. `ci --affected`, five stress rounds (add `--test photograph_scrolled` of pathlamp-tui and `--test picture_output` of pathlamp-term to `stress-images.sh`), merge.
  The trials of pieces in the terminals: `untracked/milestone-6-scripts/bands` (`run2.sh kitty|zellij <display> <the folder that holds bands>`).
* **After it:** picture-is-not-sent-again (3 points; adjusted 2026-12-31 after trials in kitty and zellij), then the mutants of the milestone.
* **Andreas has not seen the demos** of formulas and images yet (`untracked/demos-pictures-2026-12-28.md`, sections 6 and 9); he takes them another day, formulas in sentences first.
* The weekly stress run may run in the afternoon (told by the release 5 session, 2026-12-29); it plans one for 2026-12-30 after noon and writes before and after. No stress, soak or mutation run beside it.
* The demo (`untracked/demos-pictures-2026-12-28.md`) has section 8 on both stories, tried in kitty and zellij. Sections 5 and 7 have not been tried in zellij. The script: `untracked/milestone-6-scripts/demo-speed.sh`.
* Scripts: `untracked/milestone-6-scripts` (`red.sh`, `ci-affected.sh`, `pl-orch-ci.sh`, `stress.sh`; the README there says how).

**Questions for Andreas**, with the default taken; nothing waits for them:
* The questions in the demo (`untracked/demos-pictures-2026-12-28.md`, section 6). Defaults: raised formulas yes, tiny limits of sums kept, a lone `x` up to 5 % smaller yes, the underline of a selected one is good enough, an underline for a formula in a link yes. None is built yet.

**Answered by Andreas 2026-12-28** (told by the orchestrating session): images as by default (P126), six stories, go ahead; mermaid diagrams as pictures are not in 0.4 (P127) and stand in `plan/backlog.md`.

**Stress of core and tui**: leave out the unit tests of tui as a whole (`--lib`): on one CPU they take more than six minutes a round. A name filter (`--lib draw`) takes a second or two.

**Pushes:** the release 5 session pushes `main` when it may (last known 2026-12-28, 08:53 UTC, up to `b895345a`), not this one.

**No test may reach a real pane.** Claude's shells run in Andreas's zellij and have its variables. On
2026-12-26 and 27 random walks of two reviews pressed `S`, the send key, and pasted test text into at least one
real pane. Every probe, test run, `ci`, `red` and `stress` is started without `ZELLIJ*`, `TMUX*` and
`KITTY_*` (`env -u …`), and every brief says so. The story tests-reach-no-real-pane (the session of release 5)
makes `xtask` do it.

**Then:** the mutants of the milestone. The other parts of 0.4 are core 6 (the technical debt), tui 10 and tui 13. Each story is adjusted against the code
before it is given out.

**Mathematics was split** (2026-12-27) after a study with programs that were run: 8 points became seven
stories, 28 points. What was hidden in it is what every picture needs: the main loop that sends (it wakes for
events and the key timeout only) and a room in the layout whose rows are blank (the viewer knows a
drawing by its characters' classes). The study also showed that mathra's own SVG holds the TeX as text, that
it can panic and that hostile TeX can take it 145 ms; and that a formula on reversed cells cannot be seen.
What was decided is in each story. If 0.4 is to be shorter, formula-in-a-paragraph can be left out.

**How a story goes here:**
* **Changed 2026-12-29** (P129, `docs/execution-guide.md`): only stories that touch sanitising, the source map or the main loop have a separate test writer; sonnet unless the story
  names a reason for opus; `ci --affected` for a story, the full `ci` on `main` before a push. Where the lines below say otherwise, this holds.
* Contract by the orchestrator on the story's branch, then a brief for an opus test
  writer, who makes `red:` commits; the orchestrator reads them; an opus
  implementer, who may not change them; the orchestrator reads the diff; an opus
  review with random walks or fuzzing for anything that changes the viewer's
  state or parses; mends with red tests; a second look; `red`; `ci`; merge.
* Briefs and probes are kept outside git. Each brief has the exact cargo prefix, what
  is not allowed (`ci`, `red`, contracts, pushing, sudo), the disk limit, and that every
  commit compiles with all its test modules.
* Every probe, demo and viewer started by hand has its own `HOME`, `XDG_STATE_HOME`,
  `XDG_CACHE_HOME` and `XDG_CONFIG_HOME`. No git blame, diff or status in folders with
  hostile test files.
* `red`: one commit at a time (`c^..c`) from a detached worktree at `main`; it runs only
  the test programs the commit changed, one to five minutes each. A `ci` takes some 15
  minutes with its build.
* **One full build at a time over all sessions**, by message. None is started under
  120 GB free, 60 GB are kept; a build folder with the whole viewer is 55 to 60 GB, one of `red` up to 114: delete
  it when a worktree is idle.
* A worktree gets the name of its story or join, and a script stops when making it fails: on 2026-12-27 a chain of commands
  went on in another session's folder and merged into its branch.
* `main` is merged in before the `ci`, never rebased. Two finished stories may share a
  branch and a `ci`.
* pathlamp-core and pathlamp-tui are tested with both `-p` in one command.
* What reviews have taught: no merge while one runs; a mend of a wait, a lock or a place
  is reviewed again; the tests of one story can hold the old rule of another, which
  shows only when they are run together.
* The local `ci` does not run the tests of the build without default features, GitHub's does: tests of symbols,
  outline or callers are run once with `--no-default-features`, or begin with a look at `cfg!(feature = "tree-sitter")`.
  The same will hold for the feature `pictures`.
* A mend that is taken to a patch is taken with its whole story branch (`git log <merge>^1..<merge>^2`), or it
  is said what is left out and why. Two commits of table-of-missing-cells went to 0.2.1 without the ones that let
  a short row move sideways with its header; only the `ci` of the release found it.

**Demos that wait for Andreas** (outside git, the orchestrating session has the list):
larger arrows and the light theme; `=` and its memory; copying a diagram; a
search into a diagram, with the colours of `=`; formulas known as formulas, and their colour.

**Stress, soak and mutants** are allowed while Andreas is away, one heavy job at a time.

## Decided by Andreas

P118 (what 0.4 has), P120 (young libraries, the font licence, Rust 1.92,
`=`) and P122 (the choice made with `=` is kept for the file) in
`docs/decisions.md`. How the web client fits the web shell, if at all, is
open on purpose.

## Waits for Andreas

* The first publish of `pathlamp-draw` by hand, before the first release
  that has it (`docs/releasing.md`). A patch of 0.2 before that is cut from
  the tag `v0.2.0`.
* In mathematics: a look at pictures in his own kitty and zellij.

Answered on 2026-12-27: `ttf-parser` may be excepted, so formula-svg waits for nothing (P124).
**Reported 2026-12-28**, with Andreas's yes, from his account by the orchestrating session (P125):
[mathra 317](https://github.com/matheusmota-dev-br/mathra/issues/317), a panic on `\textcolor` in `\text`, and
[comrak 1017](https://github.com/kivikakk/comrak/issues/1017), a panic on a footnote. This session answers nothing there; if an author
replies, it tells the orchestrating session. When a version with the mend is out, see whether our own guard can go.

## Kept from the study

`/var/tmp/pathlamp-drawing-study` has the throwaway programs and the
screenshots (235 MB). It may be deleted when the pictures are done.
