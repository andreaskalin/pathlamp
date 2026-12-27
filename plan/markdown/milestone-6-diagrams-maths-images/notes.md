# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-27, 17:12 UTC)

Written so that a fresh session can go on from here.

**Who.** Three sessions: "Pathlamp session orchestration" (questions for Andreas,
gives out the build turn for now), the one of release 5 (`HANDOFF.md`, the
journal, security mends), and this one,
0.4. **Nobody pushes `main` or a branch** until the orchestrating session says so;
merging into local `main` goes on. Andreas travels: demos are collected for him.

**Done and on `main`:** drawing-study, diagram-text-crate, picture-capability,
picture-output (not called by the viewer yet), mermaid-diagrams,
markdown-as-written, format-choice-kept, diagram-arrows, mermaid-copy,
mermaid-source, markdown-source-colours, formulas-in-the-model,
tex-colours, tex-colours-in-render. In release 5, by this session: parser-panic-ends-nothing,
red-builds-what-it-runs, deep-line-costs-little.

**Limits on the machine** (agreed with the orchestrating session): at most two agents that build at a time, each with
`-j 6`, 6 test threads and one cargo command at a time; nothing heavy while anybody's full `ci` runs; no conclusion
from a test of time under load; a paused worktree keeps no build folder. A red check needs no turn any more.

**Done for the patch 0.2.1:** branch `patch-021-markdown`, tip `4a557bd4`, given to the orchestrating session,
which has joined it to `release-0.2.1` with six commits more of table-of-missing-cells, and runs the `ci`. The branch and `../pathlamp-wt/patch-021`
stay until 0.2.1 is published, without a build folder. A document whose tables miss more than 500,000 cells is
shown whole as its source, with a notice: a longer mend that kept the table as a paragraph lost cells once and
was given up for less code. At most 16 marks on a line, two columns of indent counting as one. `red` 16 of 16,
two opus reviews ("join it"), all 73 hostile files end under 8 GB (3.9 GB at most, for 1 MB). `622897a6` and
`ef158adb` do not compile alone, and `0337c3f0` has a failing test. Left alone there: a link definition, `---` and a
table without empty lines between lose cells in 0.2.x, not in `main`.

**Merged 2026-12-27, 15:55 UTC: deep-line-costs-little and tex-colours-in-render** (`76023a67`; `ci` 12,671 passed).

**In its second look: pictures-in-the-viewer** (5 pts), `../pathlamp-wt/pictures-view`, `738d773f` with `main` of 15:15 merged in.
The three findings of the first review are mended, that diff is read. The reviewer (worktrees `pictures-review` and
`pictures-main`, both built) has found no defect so far: the suites of pathlamp-term and -platform pass, the seven PTY test
programs ten times; SIGTERM takes 0.01 s, SIGTSTP 0.25 s at most. The four bad runs of 120 are explained by a slow
start, `main` does the same. Signals before, during and after `enter`: none bad; `p_moments.py` 319 of 320, the one (after a burst of SIGTSTP and SIGCONT the viewer did
not come back) is being explained. Left for it: the walks with and without pictures. `red` is done for the three mends too, 14 of 14 in all; `main` of 17:10 is merged in (`6ab857f8`).
Then: mends if any, `ci`, **stress** with a time limit (ask for the turn), merge. Filed: end-past-a-stuck-terminal (release 5), older than the pictures. On a non-blocking terminal the branch waits where
`main` ended by itself and left the terminal in disorder: accepted.

**In work: formula-svg** (4 pts), `../pathlamp-wt/formula-svg`. The acceptance tests are written and read (46 were red), an opus implementer works.
The tests and the implementer found that mathra has no bounds: 28 bytes of `\chemfig` ask for 8 GB, macros and nested commands of `physics` grow
without end. So the story on the branch has two more limits: the tree is weighed before the layout (`load.rs`), and only plain macros are read (`growth.rs`, a
strict scan that refuses, no expander: a first version that followed TeX was given up). Left there: the fuzz run against that guard, the stack, the
licences, all checks; then my reading, an opus review with fuzzing, `red`, `ci`. If the guard does not hold: draw in a process of its own with a limit on memory
and time, which would hold against anything, and is a contract change. room-for-pictures begins when pictures-in-the-viewer is merged.

**What waits for others:** `main` is pushed only after 0.2.1 is published, which waits for Andreas (through the
orchestrating session), and has git-waits-on-a-pipe and deep-line-costs-little in it now. The report to
comrak's author waits for the same.

**No test may reach a real pane.** Claude's shells run in Andreas's zellij and have its variables. On
2026-12-26 and 27 random walks of two reviews pressed `S`, the send key, and pasted test text into at least one
real pane. Every probe, test run, `ci`, `red` and `stress` is started without `ZELLIJ*`, `TMUX*` and
`KITTY_*` (`env -u …`), and every brief says so. The story tests-reach-no-real-pane (the session of release 5)
makes `xtask` do it.

**Next, in order** (none waits for an answer), after those above: room-for-pictures, formula-bitmaps, mathematics (the first
picture a reader sees; stress, and Andreas's look in kitty and zellij), formula-in-a-paragraph,
inline-formulas, images-in-the-terminal, mermaid-as-pictures; then the mutants of the milestone. The other
parts of 0.4 are core 6 (the technical debt), tui 10 and tui 13. Each story is adjusted against the code
before it is given out; the last three once mathematics is done.

**Mathematics was split** (2026-12-27) after a study with programs that were run: 8 points became seven
stories, 28 points. What was hidden in it is what every picture needs: the main loop that sends (it wakes for
events and the key timeout only) and a room in the layout whose rows are blank (the viewer knows a
drawing by its characters' classes). The study also showed that mathra's own SVG holds the TeX as text, that
it can panic and that hostile TeX can take it 145 ms; and that a formula on reversed cells cannot be seen.
What was decided is in each story. If 0.4 is to be shorter, formula-in-a-paragraph can be left out.

**How a story goes here:**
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
Faults in mathra and comrak are reported from Andreas's account, but he reads each text first, and
the orchestrating session puts them forward; this session writes the texts and sends nothing (P125).
The one to mathra's author suggests `skrifa`. Nothing about a fault that 0.2.x or `main` still has
before 0.2.1 is published and `main` is mended. Both texts are written (outside git), and Andreas has said
ok to them; the one to comrak waits for the two things above.

## Kept from the study

`/var/tmp/pathlamp-drawing-study` has the throwaway programs and the
screenshots (235 MB). It may be deleted when the pictures are done.
