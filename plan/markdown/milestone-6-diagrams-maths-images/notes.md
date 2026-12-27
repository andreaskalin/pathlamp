# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-27, 08:31 UTC)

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

**In progress: tex-colours** (3 pts), `../pathlamp-wt/tex-colours`. The contract and the tests are in
(four red commits, `4fb1e48d` to `7f02fc22`; their `red` runs in `../pathlamp-wt/tex-red`, a worktree
to delete afterwards); since 08:23 an opus implementer. Settled: the highlighter gets the formula's own
opening sign before the TeX, since LaTeX's syntax reads it as text otherwise. Then the diff, an opus
review, `main` merged in, `ci`.

**In progress: pictures-in-the-viewer** (5 pts), `../pathlamp-wt/pictures-view`. `red` 11 of 11. The opus
review says merge and found no change in a viewer without pictures; kitty and zellij were looked at. It
found three faults in sending, which an opus agent mends since 08:08, each with a red test: a signal from
outside waits up to 8 s while a large picture is sent to a slow terminal; a terminal left with
`O_NONBLOCK` ends the viewer; a virtual client with a picture spins. Then: the diff, a second look at the
first mend (a lock), `red` for the new ones, `main` merged in, `ci`, **stress** with a time limit, merge.

**In progress: parser-panic-ends-nothing** (3 pts, release 5, done by this session),
`../pathlamp-wt/parser-net`, at `1814c000` with `main` merged in, formulas-in-the-model included.
Implemented, the diff read, `red` 10 of 10, 60 million random texts without a failure; since 08:26 an
opus review (`../pathlamp-wt/parser-review` and `-main`). Then mends, `ci`, merge. After it
**deep-line-costs-little** (release 5). Both come before any push of `main`.

**In progress for the patch 0.2.1:** branch `patch-021-markdown` in `../pathlamp-wt/patch-021`, from
`release-0.2.1` (`f47b48d3`), which itself belongs to the orchestrating session; that session runs the
`ci` of the patch. (1) A small table with a wide header takes gigabytes: 94c044d9 (markdown) and 57341b9b
(layout) are taken over from `main`; e4c0acec, the same in CSV files, is left to that session. And a limit
of 500,000 missing cells for a document before the parser sees it, since comrak 0.55's own tree takes most.
(2) A long line of `>`: a limit on the marks of containers on a line, 32 if time and memory allow, else 16;
the rest is text. The new fact is not in `doc.info`. The tests are in (13 commits, `d33705b5` to
`b988465d`); since 07:36 an opus implementer. Then an opus review, `red`, and that session takes the branch.
0.2.0 has no panic in its parser, so the net is not needed there.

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
