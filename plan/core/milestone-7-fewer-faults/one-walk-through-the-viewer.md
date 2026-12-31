# One random walk goes through the whole viewer

As a maintainer
I want random keys, commands, reloads, resizes, late jobs and prompts in any order, with the same checks after each step
so that faults that need two features at once are found before a reader or a review finds them.

## Refinement

* **Why:** the random tests of today each hold one feature (clicks, panes, twins of a reload). Reviews find most of their
  faults by walks written for the occasion and thrown away.
* **What holds after every step**, whatever the step was:
  1. the session and the view are on the same place in the text, and the cursor is on the screen where a mode says so;
  2. nothing panics, and the screen has no escape sequence of the document's;
  3. what an action ends is gone: a message of a job that has ended, a chosen link that is not on the screen, a
     selection of a document that is closed;
  4. a frame drawn anew from nothing is the frame shown;
  5. when all jobs have ended, the screen is that of a viewer opened now at this place, as far as the rules say so.
* The steps are chosen by weight, and a failing walk gets shorter by itself (proptest). Time is a clock of the test's.
* A short run in each `ci`, a long one with the weekly stress. **Findings follow P138**: only grave ones go to 0.3.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-tui (tests)
* **Depends on:** nothing; better after the 0.3 stories of selections and links
* **Points:** 5. **Model:** opus

## Adjusted (2026-12-31)

**What exists** (all in `crates/pathlamp-tui/tests/`)

* `panes_random_panics.rs` is the nearest: keys, commands, resizes and reloads, 64 cases, more by `PROPTEST_CASES`. It checks
  for panics only. `several_in_one_request_property.rs` has strategies for commands. `large_file_property.rs` and
  `large_again_property.rs` compare with a twin.
* Helpers: `mouse_common` (open, keys, mouse, screen, state), `job_gate_common` (`Gate`, holds a job), `click_ends_common`
  (a clock of the test's), `no_watch`. `Session::hold_*` (`crates/pathlamp-core/src/session.rs:991-1386`) holds each kind of job.

**The five checks: what holds today, by reading**

| Check | Holds? | How to ask it |
|---|---|---|
| 1. same place | After a dispatch, with exceptions: a search prompt that waits, a prompt open, the directory pane or help focused (P29), the record view. **Not right after a resize**: `FrontEnd::resize` does not tell the session, the next command does | After a command that changes nothing. "The cursor is on the screen" is asked after a key that moves it, not after the wheel (P133) |
| 2. no panic, no escape sequence | No known fault is open | No control character in any cell. The real bytes are pathlamp-term's and have tests there |
| 3. what an action ends is gone | **The story is wrong about the link**: by P134 the wheel leaves a chosen link, also when it goes off the screen | Enter follows no link that is off the screen; after a key that navigates no link is chosen; no selection is of a closed document; no message is of an ended job |
| 4. frame drawn anew | Should hold; `Event::Resumed` draws in full | Compare the cells before and after it |
| 5. as a viewer opened now | Only with the same choices made in the twin | The twin gets the same size, options, format, wrap, search and place. Left out of the comparison: messages, history, the limit on coloured tokens |

**Known open faults that will stop the walk**

* In release/milestone-5: heading-letter-over-reload, walking-words-go-with-the-finder, typed-command-keeps-its-message,
  moving-on-ends-the-choice-of-a-link, wheel-leaves-a-selection, highlights-stay-when-a-stream-grows,
  follow-moves-to-the-second-write.
* In release/milestone-6: prompt-over-a-record (its second case), prompt-over-several-reloads,
  back-to-the-row-in-a-changed-file, switch-keeps-the-screen, record-view-scroll.
* So the walk has a list of known faults: a pair of steps it does not make, or a check it leaves out after a step, each with
  its story's name. It is taken out by the story that mends it. Which are still open is looked up when the story begins.
* Begun before the stories of selections, links and prompts are in, it finds mostly these. It may be built, but the long run
  is best made after them.

**Settled**

* **A fault put in on purpose:** a test in `tests/` cannot reach a seam that is `cfg(test)` in the library. So each check is
  a function of what was seen (screen, state, answers) and is tested with an altered one. In addition each is tried once
  with a mended fault put back by hand, and noted here.
* **Running a failure again:** the steps are printed as Rust, ready to be a fixed case. No files of proptest's: they no
  longer fit when a step is added (`panes_random_panics.rs` does without them too).

**Split** (over 5 as it stands)

1. **one-walk-through-the-viewer, 5 points:** the steps, checks 1 to 4, the list of known faults, the short run in `ci`.
   - [ ] Checks 1 to 4 as in the table, each shown to fail by an altered observation.
   - [ ] The steps cover the three key profiles, the mouse and wheel, panes, prompts, the record view, reloads (another text
         too), resizes, closing and opening.
   - [ ] A failure prints its steps as a test that can be pasted in.
   - [ ] An entry of the known faults names its story.
   - [ ] The run in `ci` takes at most 15 s (about 64 walks), measured and noted here.
2. **the-walk-ends-as-a-viewer-opened-now, 5 points:** check 5, late jobs, the long run.
   - [ ] Each kind of job can be held and let go by a step (colours, links, outline, formatting, reading, drawings, git marks,
         index).
   - [ ] When all jobs have ended, the screen is that of the twin; what is left out is listed with the reason.
   - [ ] A long run has been made, its findings filed by P138, its time noted here.

**Files:** new `crates/pathlamp-tui/tests/whole_viewer_walk.rs` and a folder `whole_viewer_common/`.
**Roles:** one implementer each; tests only. **Beside:** turns-are-measured.
