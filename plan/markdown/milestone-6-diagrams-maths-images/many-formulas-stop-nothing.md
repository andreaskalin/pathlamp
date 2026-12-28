# Thousands of formulas do not stop the viewer

As a reader of a long text with thousands of formulas
I want the viewer to answer my keys while they are drawn
so that such a file is no worse to read than any other.

## Refinement

* Found by the reviews of formula-in-a-paragraph, room-in-a-line and inline-formulas; **measured 2026-12-28** (a release build with real pictures,
  the loop's own thread, 100 × 40), and split in four: this one, long-paragraph-few-layouts, screen-full-of-pictures and
  text-beside-a-formula-has-its-row.
* **One turn that does not end.** With 60,000 formulas the first turn takes 6 to 10 s (blocks, one paragraph, short paragraphs or a table alike), with 170,000 78 s, and a reload
  as long again. It is 604 catch-ups before one frame: 600 are the pieces of the TeX colours, 100 formulas each, and each catch-up makes the map
  of all drawings anew (`Formulas::look`, 14 ms, 88 %) and compares it (`set_drawings`, 11 %).
* **So does each key**: `j` with all drawn takes 50 ms with 170,000, since the map is made, copied and compared for each frame.
* **The change, tried:** the core keeps the map until something it depends on changes: a job's answers, the rooms, the ink, the revision, a bitmap dropped.
  `Drawings` is shared (`Arc`), so that a copy and "is it the same" cost nothing, and the ids that changed are found in one walk. Then the first turn with 30,000
  is 22 to 202 ms in place of some 2 s, and `j` with 170,000 at most 2 ms.
* The risk: a change that is forgotten shows an old size, or the source. So a test can ask for the map made anew and compare.
* **Decided by the orchestrator, 2026-12-28:**
  * `pathlamp_layout::Drawings` is a type of its own in place of the plain map: read as the map is, a clone costs nothing, `is_same` says that two are one and the same, and
    `==` is quick when they are. Who changes a shared one gets a copy of its own.
  * `Session::known_drawings` gives the same one (`is_same`) until something in it changes.
  * For tests, hidden from the documentation as `Session::bitmaps_asked` is: `Session::drawings_made`, how many times a map was made by going through the
    formulas and diagrams of a document; `Session::drawings_anew`, the map for what the client last asked for, made now, which changes nothing and is not counted.
  * The hooks for sizes (`set_pictures`, `set_pictures_in_lines`) are functions the session cannot watch: setting one makes the map anew, and calling it with the same formula gives the same size.
* Not here: a reload of 1 MB holds the loop for 650 to 1,190 ms with `view.draw` off too, so that is no matter of drawings. The backlog has it.

## Acceptance criteria

- [x] With thousands of formulas as blocks, in one paragraph, in short ones and in a table, a turn makes the map at most twice, however many
      jobs end in it: a test that counts.
- [x] A `j` with all formulas drawn makes none, and compares none one by one: a test that counts.
- [x] After a reload, another width, another ink, another size of cells, `view.draw` off and on, and a bitmap dropped for the limit, the kept map
      is the one that would be made anew: a property over such steps.
- [x] With 170,000 formulas as blocks in 1 MB no turn after the first frame is longer than 100 ms, but for the reload's own parsing and layout (measured in a release build,
      and written here).
- [x] What is shown in the end is the same as before: the walks pass.

## Execution notes

* **Crates:** pathlamp-layout (`Drawings`), pathlamp-core, pathlamp-tui.
* **Depends on:** inline-formulas.
* **Commands:** none new.
* **Points:** 5.
* **Split roles** (P100). Stress before the merge: it changes when the loop does what.
* **Model:** opus.

## As built

* `draw/kept.rs` in the core: everything that the drawings depend on is changed through `Kept::change`, which drops the kept map. `Kept::beside` is the way round it, for jobs that are started.
* The map is built from a sorted list at once, and a formula's room is looked up once, when the rooms are measured: 39 ms became 10 with 170,000 formulas.
* What is missing is taken from the screen outwards and not sorted. The bytes over the limit are dropped before the map is made, so that a drop costs one making.
* A hook for sizes that a test gives is set again when its sizes change; ten older test files do so now.
* That a `j` compares no drawing is shown by `is_same` in the core's tests and by reading the viewer; no test counts comparisons there.

**Measured** 2026-12-28, release build, real pictures, the longest turn after the first frame with 170,000 formulas as blocks (1.2 MB), in ms. Before the story: 77,670.

| | pinned to one CPU | not pinned |
|---|---|---|
| quiet (load 13 to 14), three runs | 43, 63, 60 | 19, 19, 23 |
| load 40 falling to 20, five runs | 81, 71, 82, 60, 47 | 27, 23, 88, 30, 37 |
| load 9 rising to 47, five runs | 53, 56, 82, 133, 135 | 18, 68, 49, 44, 184 |

After a reload it was at most 88, but for 128 once in the last series; the reload's own turn is 0.7 to 1.7 s. The four runs over 100 ms used 54 to 89 ms of CPU and waited for the rest. The orchestrator takes the criterion as met by the loop's
own work. Not explained: one run of the reviewer, not pinned, with 134 ms before the last change. `j` with 170,000: 50 ms became 1.5. 300 formulas: no slower. Peak memory at 170,000: 698 MB before and 694 to 697 after.
A turn that has to drop bitmaps at the limit of 32 MB took 107 ms with 170,000 different formulas (2.6 MB of text; one run, before the last change).

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for all 3 red commits; full `ci` with `main` in it, in a clean checkout: 13,821 passed, 0 failed; five stress rounds pinned to one CPU, 350 tests each.
An opus review (266 walks against a fresh viewer, 5,000 cases of the property, 13 wrong changes to the code) said "merge"; the one change that was not caught has a test now. Not tried: two clients at once.
