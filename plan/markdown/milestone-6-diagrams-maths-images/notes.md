# Notes of milestone 6: diagrams, mathematics and images

## Where the work is (2026-12-27, 05:45)

Written so that a fresh session can go on from here.

**Who.** Three sessions: "Pathlamp session orchestration" (questions for Andreas,
gives out the build turn for now), the one of release 5 (`HANDOFF.md`, the
journal, security mends; stopped since 04:04, its context is full), and this one,
0.4. **Nobody pushes `main` or a branch** until the orchestrating session says so;
merging into local `main` goes on. Andreas travels: demos are collected for him.

**Done and on `main`:** drawing-study, diagram-text-crate, picture-capability,
picture-output (not called by the viewer yet), mermaid-diagrams,
markdown-as-written, format-choice-kept, diagram-arrows, mermaid-copy,
mermaid-source, markdown-source-colours.

**Waits for its `ci`: formulas-in-the-model** (5 pts), branch of that name in
`../pathlamp-wt/formulas`. All findings of two reviews are mended, `red` 21 of 21, `main`
merged in; the `ci` runs at `45e1eaa7` since 07:48. Then: merge with `--no-ff`, tick the story
with "As built" and "Verified", a demo, the binary, the turn. For the story file: the rule is
in `docs/architecture.md`; the text is parsed again with an image of each formula in its
place, and a net reads a paragraph as text where that would lose any; a table row that
starts with `[^` or a fence's marks holds no formula with a bracket or a backtick;
`H$_2$O` and `2$\times$3` hold none, `$5 - 6$` does. Fuzzed with more than 170 million texts.
Found beside it, in release 5: parser-panic-ends-nothing, code-spans-after-an-open-one.

**In progress: tex-colours** (3 pts), `../pathlamp-wt/tex-colours`, on top of
formulas-in-the-model: the contract is in; since 07:48 an opus test writer.

**In progress: pictures-in-the-viewer** (5 pts), `../pathlamp-wt/pictures-view`:
implemented (`2ec92fd3`; 7,552 tests, the PTY tests twenty times), the loop's diff read,
`main` merged in (`ef0fcdf4`). `lifecycle.rs` is not touched. Since 07:26 an opus review,
with random walks against `main` and a look in kitty and zellij under Xvfb
(`../pathlamp-wt/pictures-review` and `-main`). `red` for the eight of the tests runs in
`../pathlamp-wt/two-red`; left: `b32dc6b6`, `c0a460b6`, `a5955c90`. Then: mends, `ci`,
**stress** with a time limit, merge.

**In progress beside them: parser-panic-ends-nothing** (3 pts, release 5, taken over by this
session on 2026-12-27), `../pathlamp-wt/parser-net`, from `main`. A line of markdown makes
comrak 1.4 panic, which ends the viewer. 0.2.0 (comrak 0.55) does not have that fault. The
contract, the study and the tests are in (34 red in five commits, `c4ee8cad` to `39033897`);
since 07:18 an opus implementer. The net and the mend of the cause are separate commits.
Then an opus review. `red` for it and for pictures-in-the-viewer runs since 07:18
(`../pathlamp-wt/two-red`). **Nothing of it
goes into the patch 0.2.1** (studied: 0.2.0 has no such panic). What 0.2.0 has instead, and
`main` not: a small table with a wide header takes gigabytes (mended on `main` by
table-of-missing-cells), and a line of 300 kB of `>` is not read in 30 s (mended by comrak 1); this
session patches both. No report to comrak's author before 0.2.1 is
published, `main` is mended and Andreas has read the text (P125).

**In progress for the patch 0.2.1:** branch `patch-021-markdown` in `../pathlamp-wt/patch-021`, from
`release-0.2.1` (`f47b48d3`), which itself belongs to the orchestrating session; it runs the `ci` of
the patch. (1) The table that takes gigabytes: 94c044d9 (markdown) and 57341b9b (layout) are taken
over from `main` with their red commits; e4c0acec, the same fault in CSV files, is left to the
orchestrating session. And a limit of 500,000 missing cells for a
document before the parser sees it, since comrak 0.55's own tree is what takes most. (2) A long
line of `>`: at most 16 marks of containers on a line, the rest is text (real files have at most 6);
the rule is at the head of `nesting_limit.rs`. The tests are in (13 commits, `d33705b5` to
`b988465d`); since 07:36 an opus implementer. Then an opus review, `red`, and the orchestrating
session takes the branch.
Measured before the mends, 107 patterns to 4 MB and 28 nestings to 100,000 levels, 8 GB and 30 s at most:
105 patterns end, the slowest in 10.3 s; the table of 50 kB is out of memory, `>` of 1 MB does not end;
no nesting crashes. On `main` too a line of `> - ` takes much (1 GB for 100 kB): the story
deep-line-costs-little in release 5 brings the limit there.

**Next, in order** (dependencies allow it, and the first three wait for no answer): tex-colours,
pictures-in-the-viewer (stress), room-for-pictures, formula-svg, formula-bitmaps, mathematics (the first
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
  120 GB free, 60 GB are kept; a build folder with the whole viewer is 55 to 60 GB: delete
  it when a worktree is idle.
* `main` is merged in before the `ci`, never rebased. Two finished stories may share a
  branch and a `ci`.
* pathlamp-core and pathlamp-tui are tested with both `-p` in one command.
* What reviews have taught: no merge while one runs; a mend of a wait, a lock or a place
  is reviewed again; the tests of one story can hold the old rule of another, which
  shows only when they are run together.

**Demos that wait for Andreas** (outside git, the orchestrating session has the list):
larger arrows and the light theme; `=` and its memory; copying a diagram; a
search into a diagram, with the colours of `=`.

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
before 0.2.1 is published and `main` is mended.

## Kept from the study

`/var/tmp/pathlamp-drawing-study` has the throwaway programs and the
screenshots (235 MB). It may be deleted when the pictures are done.
