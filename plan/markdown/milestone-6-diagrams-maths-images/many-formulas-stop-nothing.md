# Thousands of formulas do not stop the viewer

As a reader of a long text with thousands of formulas
I want the viewer to answer my keys while they are drawn
so that such a file is no worse to read than any other.

## Refinement

* Found by the review of formula-in-a-paragraph (2026-12-28). It measured a release build, in the loop's own thread.
* **One turn that does not end.** After the file is opened the first turn takes 8 to 11 s with 60,000 formulas
  (360 KB), and 62 s with 170,000 (1 MB); a reload takes as long again. It is on `main` for formulas as blocks (10 s and 85 s).
  The cause: 604 catch-ups before one frame, about 14 ms each, and each goes through every formula of the document
  (`refresh` in pathlamp-tui's `drawings.rs`, `Formulas::look` in pathlamp-core). They seem to be the pieces of
  the TeX colours, a finished job each. That was not counted: count it first.
* **A long paragraph is laid out again for every job's drawings**, and for every formula a search opens
  (`drawn_otherwise` and `changed_pieces` in `window.rs`):

  | formulas in one paragraph | a turn while pictures come | `n` into a formula |
  |---|---|---|
  | 1,000 (100 KB) | at most 17 ms | 13 ms |
  | 2,000 (200 KB) | 28 to 40 ms | 25 ms |
  | 10,000 (1 MB) | about 150 ms, at most 222, for some 60 turns | 129 ms |
  | 10,000 as blocks (1 MB) | 2 ms, at most 18 | 10 ms |

* With 170,000 formulas drawn, `j` takes 32 to 43 ms.
* **Formulas within lines cost the same way** (the review of room-in-a-line, 2026-12-28; a release build, sizes from a test's hook that
  itself goes through the document each turn, 30,000 formulas, in ms, without pictures and with):

  | | `j` | `n` into a formula | reload | the first turns |
  |---|---|---|---|---|
  | one paragraph | 1, 14 | 0.6, 209 | 537, 4104 | 7, 3368 |
  | one table | 0.5, 8 | 1.4, 54 | 256, 2597 | 5, 2557 |
  | short paragraphs | 0.4, 7 | 1.2, 29 | 287, 2772 | 5, 2325 |

  The map of all drawings of the document is made, copied and compared at each turn (`known_drawings`, `set_drawings`).
* **A screen full of pictures** (the review of inline-formulas, 2026-12-28, a release build with real pictures; a `j`, middle and most, in ms;
  beside it with `view.draw` off): 38 pictures 1.3 and 1.3 (0.5), 174 2.1 and 2.3 (1.0), 656 10 and 12 (0.8), 1,752 57 and 103 (1.5). It grows faster than their number.
  Likely `contains` over all placements in `pictures.rs` of pathlamp-term, for each picture; the look-ups in the viewer's `formulas.rs` are little of it.
* Two ways to try for the first: once a turn has taken drawings, leave the next look to the frame; or keep the
  answer until something it depends on changes. For the second: take the drawings of a long paragraph in fewer and larger
  parts, or measure only the part that changed.
* Two small faults of the layout, from the same review, belong here since they are in the same code:
  the bytes of a link definition right above a formula that begins its paragraph are on no row, so a git mark there would not show
  (by reading); and a task's box stands alone on a row above a formula written on the next line, also with `view.join_lines` on.

## Acceptance criteria

- [ ] No turn of the loop goes through all the formulas of a document more than once, however many jobs end
      in it: a test that counts, with formulas as blocks and in one paragraph.
- [ ] Opening and reloading 1 MB with 170,000 formulas holds the loop for no longer than 100 ms at a time after the first
      frame (measured in a release build, and written here).
- [ ] While the pictures of 10,000 formulas in one paragraph of 1 MB come, no turn takes longer than 50 ms, and nor does `n` into one of them
      (measured in the same way).
- [ ] What is shown in the end is the same as before: the walks of formula-in-a-paragraph and room-in-a-line pass.
- [ ] Every byte of a link definition above a formula has a row, and a task's box shares the row it shares without a picture,
      or the story says why not.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui, pathlamp-layout.
* **Depends on:** room-in-a-line (the same code).
* **Commands:** none new.
* **Points:** 5. If measuring only a part of a paragraph proves to be more than that, it is split off.
* **Split roles** (P100). Stress before the merge: it changes when the loop does what.
* **Model:** opus.
