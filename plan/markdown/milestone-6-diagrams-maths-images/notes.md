# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-27, 10:58 UTC)

Written so that a fresh session can go on from here.

**Who.** Three sessions: "Pathlamp session orchestration" (questions for Andreas,
gives out the build turn for now), the one of release 5 (`HANDOFF.md`, the
journal, security mends), and this one,
0.4. **Nobody pushes `main` or a branch** until the orchestrating session says so;
merging into local `main` goes on. Andreas travels: demos are collected for him.

**Done and on `main`:** drawing-study, diagram-text-crate, picture-capability,
picture-output (not called by the viewer yet), mermaid-diagrams,
markdown-as-written, format-choice-kept, diagram-arrows, mermaid-copy,
mermaid-source, markdown-source-colours, formulas-in-the-model.

**The order now** (agreed with the orchestrating session, since the machine was overloaded, 156 on 32 CPUs):
the patch and parser-panic-ends-nothing first, then deep-line-costs-little, then tex-colours and
pictures-in-the-viewer. At most two agents that build at a time, each with `-j 6`, 6 test threads and one
cargo command at a time; no conclusion from a test of time under load.

**In progress for the patch 0.2.1:** branch `patch-021-markdown` in `../pathlamp-wt/patch-021`, from
`release-0.2.1` (`f47b48d3`), which belongs to the orchestrating session. It goes before all else here. A table
of very many missing cells: 94c044d9 and 57341b9b from `main`, and a limit of 500,000 missing cells for a
document; the table past it is text, with a notice. At most 16 marks of containers on a line: with 32, files of
1 MB ran out of 8 GB in 22 of 156 runs, with 16 in none. `622897a6` and `ef158adb` do not compile alone
(`65488c8a` repairs them); neither is a red commit. `red` 13 of 13. The opus review says **not to be joined
yet**: a table past the limit could lose cells, or become a heading without a notice, and a complete table with
very many lines after it was text. Their red commit is `82588c96`; the implementer tests the mend. Then: the
notice on a reload, true words in the changelog, a long random run (every word of the source is shown), the
large measurements, a second look by the reviewer (`../pathlamp-wt/patch-review`, `-base`), `red` for new ones.
Then the orchestrating session joins it, takes e4c0acec (CSV) itself and runs the `ci`. Accepted: a list
indented by four columns stops at level 8, and nothing is lost. A link definition, `---` and a table without
empty lines between lose cells in 0.2.x, not in `main`: left alone. Very short lines take 1 GB for 300 kB in
0.2.x and 184 MB in `main`: the notice does not claim it.

**Waits for its `ci`: parser-panic-ends-nothing** (3 pts, release 5, done by this session),
`../pathlamp-wt/parser-net`, `361e7bb2` with `main` merged in. Reviewed ("merge"), its four findings mended and
that diff read, 6.8 million random texts against `main`, all suites passed. `red` 10 of 10, and the four new ones
(`58478feb`, `0102d0f5`, `ed67506c`, `ff5c7231`) run in `../pathlamp-wt/patch-red`, a worktree to delete
afterwards. The turn comes after the `ci` of the session of release 5. Left as they are: labels that differ only in
their odd white space are two labels now. After it **deep-line-costs-little** (release 5). Both come before any
push of `main`.

**Paused: tex-colours** (3 pts), `../pathlamp-wt/tex-colours`, tip `12201324` and two unit tests not committed.
Contract, tests (`red` 4 of 4), implemented, the suites of core and tui passed, the diff read. The implementer waits
to be woken: the binary's tests, clippy, the budget test three times, the measurements on a calm machine. Then an
opus review with random walks against `main` (the painting of all code changed), `red` for `c7ca7cde`, `main`
merged in, `ci`. A paused worktree keeps no build folder.

**Paused: pictures-in-the-viewer** (5 pts), `../pathlamp-wt/pictures-view`, tip `2b6fc4d0`. `red` 11 of 11, the
opus review says merge, its three findings are mended and that diff is read: a signal from outside waits for
one chunk of a picture (6.5 s before, 0.4 s now), a terminal left with `O_NONBLOCK` is waited for, a virtual
client does not spin. Left: the suites of pathlamp-term and -platform; ten times the PTY tests (`pictures`,
`lifecycle`, `suspend`, `cell_size_after_suspend`, `answers_at_the_end`, `alternate_screen`, `picture_output`);
an opus look at the lock (`Wish`, `lock_to_send`), and at four of 120 random moments that failed at a load of
200, the alternate screen never entered, a slow start being the likely and unproven cause; `red` for `a96f2896`,
`5ba01687` and `fd822813`; `main` merged in, `ci`, **stress** with a time limit, merge.

**No test may reach a real pane.** Claude's shells run in Andreas's zellij and have its variables. On
2026-12-26 and 27 random walks of two reviews pressed `S`, the send key, and pasted test text into at least one
real pane. Every probe, test run, `ci`, `red` and `stress` is started without `ZELLIJ*`, `TMUX*` and
`KITTY_*` (`env -u …`), and every brief says so. The story tests-reach-no-real-pane (the session of release 5)
makes `xtask` do it.

**Next, in order** (none waits for an answer), after those above: room-for-pictures, formula-svg, formula-bitmaps, mathematics (the first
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
* `main` is merged in before the `ci`, never rebased. Two finished stories may share a
  branch and a `ci`.
* pathlamp-core and pathlamp-tui are tested with both `-p` in one command.
* What reviews have taught: no merge while one runs; a mend of a wait, a lock or a place
  is reviewed again; the tests of one story can hold the old rule of another, which
  shows only when they are run together.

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
