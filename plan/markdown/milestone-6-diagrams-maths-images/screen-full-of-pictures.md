# A screen full of formulas is as quick as another

As a reader of a page of formulas on a large screen
I want each key answered at once
so that a table of symbols is as easy to walk through as a page of text.

## Refinement

* Split from many-formulas-stop-nothing on 2026-12-28.
* A `j` takes 1.3 ms with 38 formulas on the screen, 10 with 656 and 57 to 103 with 1,752: five searches through a list, each done once for each picture.
  At 2,200 pictures: 58 % in pathlamp-term, which looks for the next picture to send (`next_picture` with `has`), 17 % in the viewer's `formulas::refresh`,
  15 % in `render_screen` (`picture_of`, `Rooms::mark`), 7 % in `present` (`contains`).
* **Tried:** look-ups by key in their place: 600 pictures 17 to 3.3 ms, 1,400 31 to 5.2, 2,200 23 to 5.6.
* The set of pictures that the terminal has whole must follow every change of what is held.

## Acceptance criteria

- [x] The work of a frame grows with the number of pictures on the screen and not faster: a test that counts look-ups or
      comparisons, or takes the time of four times as many in turns.
- [x] The bytes written to the terminal are the same as before, over random frames that add, move, change and remove pictures: a property.
- [x] The walks pass.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui.
* **Depends on:** many-formulas-stop-nothing.
* **Commands:** none new.
* **Points:** 3.
* **Split roles** (P100).
* **Model:** opus.

## As built

* pathlamp-term: sets made in the frame for what is wanted and placed; `held.rs` is the one place that changes what the terminal has, and what it has whole.
* pathlamp-tui: the pictures near the screen are a map by formula; one that is new to its formula is hashed once and looked up by its bytes. The marks of rooms are one entry for each cell.
* **Measured** by the reviewer, release, medians, before / now: with 2,000 pictures `j` 62 / 7.0 ms, a page 116 / 7.0, nothing new 148 / 5.5; with 500 `j` 6.9 / 1.7; with none not slower.
* The timing tests compare the time of more pictures with that of fewer, in turns: at most 1.15 in ten loaded runs where 1.75 is allowed (the viewer), 4.7 where 8 is (the terminal). The viewer's takes 21 to 37 s.
* Two light findings are left: a search put back in `Held::is_whole` shows as a very long run of `pictures_budget` and not as a ratio; no test has a formula's id twice in one frame.

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for both red commits; `ci` on both stories and one of release 5 together at 269ea3a58: 14,071 passed, 0 failed; three stress rounds on one CPU, 415 tests a round, passed (formula-speed, merged as 4cea5b6f).
An opus review said "merge": old and new driven alike over 21,000 random runs, a write failing at each byte, and 1.18 million random screens, without a difference.
Looked at in kitty by the implementer: the same as before pixel for pixel. After the merge the orchestrator looked at 1,300 formulas on a screen, and at a paragraph of 1,500, in kitty and in zellij: right in both, and nothing is left after `q`.
