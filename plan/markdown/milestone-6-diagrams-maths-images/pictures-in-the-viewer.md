# The viewer can put a picture on the screen

As the maintainer
I want the viewer's frames and its main loop to carry pictures
so that every later picture is placed, cut and sent in one way.

## Refinement

* Split from mathematics on 2026-12-27. picture-output built `pathlamp_term::pictures`, which
  the viewer does not call yet. This story calls it. No document makes a picture yet:
  the tests put one on a rendered screen.
* A `Screen` carries pictures beside its cells, as it carries links.
* **How a picture is cut.** Each cell of a picture's room gets a private mark when the screen is
  rendered. Whatever is drawn over it later (prompt, candidates, finder, message, status line,
  hints) overwrites the mark. Last, the cells that still have it are gathered into rectangles,
  one `Placement` each, and become blanks. So no overlay needs to know of pictures.
* Seen in kitty: text written in a cell under a picture shows through it, so a cell of a
  room that is seen is always blank.
* **Contract** (the orchestrator, before the tests), `docs/architecture.md`:
  * The process model: "A client with something to send between frames does it in
    `FrontEnd::between_frames`, called after each turn and after the first frame. It
    writes for a few milliseconds at most and says when it wants to be called again: now, at a
    time, or not until another frame. The loop does not sleep past that. Such a call is no turn
    of the session: no job is collected, no key times out, nothing is presented."
  * Terminal: "A rendered screen has beside its cells the rooms of the pictures that are seen;
    what is drawn over a room is cut out of the picture. The virtual client has an engine of its
    own, so what a terminal would be sent can be tested."

Traps:

* `Client::present` returns before it draws when no cell has changed (`runs.is_empty()`). That is
  the normal case for a picture that arrives, moves within blanks or goes.
* A frame that does not call `Frame::pictures` shows none: `present` must give the list each time.
* `Runtime::next_event` gives `None` for the key timeout only, and `turn` then runs `key_timeout`.
  With a second time to wake at, the two must be told apart, or a half typed `g` runs early.
* `Runtime::run` draws and then waits in `recv`: a picture of the first frame would wait for a
  key. And `turn` presents only when something changed; sending must not depend on it.
* The core does not depend on `pathlamp-term`: `pictures::Next` cannot be in `FrontEnd`.
* The virtual client draws with `frame::draw`, which shows no pictures by design. It needs an
  `Engine` and `draw_with_pictures`, and its clock is one that tests move.
* `Picture::new` gives a new id each time. It is made once and kept, or every frame sends it.
* `render_screen` in `view.rs` copies the body one row down, under the breadcrumbs: gather the
  rectangles after that. `render`, which `view.render` uses, must not show the mark.
* The mark is one cell wide, and nothing a file can put on the screen.
* The model of a terminal that reads the bytes is in `pathlamp-term`'s `tests/picture_output/`: share
  it with the viewer's tests, do not write another.

## Acceptance criteria

- [x] Property: for random rooms, panes and overlays the placements cover exactly the cells of the
      rooms that nothing was drawn over, none lies outside the document area, and each shows
      the part of its picture that belongs there.
- [x] A frame in which only a picture came, moved or went is written; one with the same
      cells and pictures writes nothing.
- [x] A picture is sent without a key, from the first frame on, and a key typed meanwhile is
      shown in the next frame (a test of the loop, and a PTY test whose other end answers the
      graphics query and `CSI 16 t`).
- [x] While pictures are sent, a half typed key sequence ends at its own time.
- [x] Ctrl-Z, `fg`, a program in the foreground, quit and SIGTERM with a picture half sent leave
      nothing on the screen; after `fg` it comes back (PTY).
- [x] An idle viewer with a picture on the screen does not wake up.
- [x] `view.render` has blanks where a picture is.
- [x] A client without pictures writes byte for byte what it wrote.

## Execution notes

* **Crates:** pathlamp-core (`runtime.rs`), pathlamp-tui (`client.rs`, `screen.rs`, `view.rs`,
  `front_end.rs`).
* **Depends on:** picture-output.
* **Commands:** none.
* **Points:** 5.
* **Split roles** (P100). Changes the main loop: **stress**. An opus review with random walks.
  Before the merge a look in kitty and zellij under Xvfb.
* **Model:** opus.

## As built

* The loop: `FrontEnd::between_frames` answers `Again` (now, at a time, not until a frame); a front end whose clock is not the
  loop's is not called for ever.
* The rooms of a screen are in `rooms.rs` of pathlamp-tui; a wide character half in a room is a blank. A debug setting puts a picture on
  the screen, for tests and probes.
* A signal gets the terminal after the chunk that is being sent (`lock_to_send` in `lifecycle.rs`), so SIGTERM took 0.01 s where it could take
  7.9 s. A terminal left non-blocking is waited for (`output.rs`), so a picture on its way there is whole.
* Left: a terminal that takes nothing at all holds up the signals (end-past-a-stuck-terminal in release 5, older).

**Verified** 2026-12-27 by the orchestrator: the diffs read; `red` 14 of 14; full `ci` of the branch with `main` in it, 12,876 tests passed; two opus
reviews, the second "merge" (some 500 runs with signals, 1,160 random walks; three findings of the first mended with red tests); stress, pinned to one CPU: all tests of
pathlamp-platform and -term ten times, and the 191 tests of core, tui and the binary that the pictures touch ten times. A run of all tests of those three
came to 3,593 passed, none failed, in its 100 minutes, and to no whole round. kitty and zellij were looked at before the three mends, not after.
