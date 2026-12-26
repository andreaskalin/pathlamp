# The terminal crate sends, places and removes pictures

As the maintainer
I want one place that writes the graphics protocol and cleans up after it
so that no picture is ever left on a reader's screen.

## Refinement

* Written by `pathlamp-term` alone, without a crate. ratatui-image cannot
  be used: zellij refuses its placeholders, and it writes escape sequences
  into cells (`docs/research/diagrams-maths-images.md`).
* A frame takes the whole list of pictures it shows: which bitmap, at
  which cell, which part of it in cells. The crate compares it with the
  list of the frame before and writes the difference.
* The rules learned in the study, each a test on the bytes:
  the part in pixels (`x,y,w,h`) and the size in cells (`c,r`) always
  together; bitmaps padded to whole cells; a placement deleted before it
  is placed anew; no answers asked for (`q=2`).
* `Frame::clear` erases the screen, and the pictures with it. After it,
  and after a resume, the pictures are sent again.
* Sending is cut into chunks of 4096 bytes and spread over turns of the
  loop, at most 64 kB a turn. A picture is placed when all of it is sent.
  No other graphics command is written in between.
* In the study a new picture in kitty was invisible until a later cell
  was written. A cell is written again 100 ms after such a frame, unless
  Andreas sees that his real kitty does not need it.
* The store in the terminal is limited: pictures not shown for long are
  deleted there when what was sent passes 64 MB.
* ⚠️ Andreas looks at the result in his real chain (kitty, and zellij on
  the remote host over ssh and et).

## Adjusted (2026-12-26, the orchestrator)

**Contract**, goes into `docs/architecture.md` (Terminal) before the tests:

* `pathlamp_term::pictures::Picture`: a PNG and its size in pixels, already
  padded to whole cells by who made it. It gets an id of its own in the
  terminal. PNG and not raw pixels: 24 kB against 770 kB for a flowchart.
  Only base64 of it is written, so nothing in it reaches the terminal as a
  sequence.
* `Placement`: a picture, the cell of its top left corner, and the part of
  it that is shown, in cells. One picture may have several placements: a
  popup is cut out of it that way.
* `Frame::pictures(&[Placement])` takes the whole list. A frame that does
  not call it shows none. With `images` at `none`, or no cell size, it
  writes nothing.
* `pictures::send()` is called by the loop each turn: it writes chunks
  until 64 kB or 8 ms have passed, whichever comes first, and says whether
  more waits, and when it wants to be called next. The loop must not sleep
  past that.
* What is in the terminal is one state behind the terminal lock, pure
  inside (time and bytes go in and out), as the query engine is.

**Decided, not covered by the study:**

* A frame that must place or delete while a picture is half sent ends that
  transfer with an empty last chunk (`m=0`), writes its commands, and sends
  the picture again from its start afterwards. Waiting for the end would
  leave an old picture over new text for as long as the line is slow.
  **Not tried in a terminal**: try it in kitty and zellij, as the study did
  (Xvfb), before the merge.
* A placement is known by picture, cell and part: one that is in both
  frames is left alone, any other is deleted or placed. Deleted before
  placed.
* The restore routine ends a half written chunk and a half sent picture,
  then deletes every picture with its data, before the alternate screen is
  left; without the alternate screen too. Also in `force_back`. It writes
  nothing when no picture was sent.
* After `Frame::clear` all placements count as gone, and the pictures are
  sent again. A clear is every full redraw, so on kitty the data may still
  be there: whether placing alone is enough is to be tried; sending
  again is the safe way.
* A changed cell size makes every picture wrong: the client makes new ones.
  The old are deleted when they are no longer placed.

**Tried in kitty 0.45.0 and zellij 0.45.1** (Xvfb, 2026-12-26, with a
throwaway implementation):

* A transfer ended early with `m=0` works in both; the picture comes whole
  when it is sent again. That last chunk needs `q=2` too, and `q=2` is the
  first key of every command: a command cut off before it is answered,
  and the answer is typed at the shell.
* Placing after a clear without sending again fails in both.
* After a `SIGCONT` without a suspend, zellij leaves the pictures on the
  shell's screen unless they are deleted before the alternate screen is
  entered again. So taking over deletes them.

## Acceptance criteria

- [x] The bytes of a frame with a picture that is new, moved, cut at the
      top, at the bottom and at both sides, and gone, follow the rules.
- [x] A frame with the same pictures as the one before writes no graphics
      sequence.
- [x] Quit, a panic, SIGTERM and Ctrl-Z each delete every placement before
      the alternate screen is left; after `fg` the pictures come back
      (PTY tests).
- [x] While a picture of 3 MB is sent to a slow terminal, a key is
      answered in the next frame.
- [x] A scroll while a picture is half sent moves what is on the screen in
      that frame, and the picture comes afterwards.
- [x] Property: after any sequence of frames, clears, sends and a restore,
      a model of the terminal that reads the bytes shows the placements of
      the last frame that have been sent, and nothing after the restore.
- [x] With `images` at `none` not one byte of the protocol is written.

## Execution notes

* **Crates:** pathlamp-term.
* **Depends on:** picture-capability.
* **Commands:** none; seen through mathematics and images-in-the-terminal.
* **Split roles** (P100). Changes the loop's work per turn: stress.
* **Model:** opus.

## As built

* `pathlamp_term::pictures`: `Engine`, pure, behind the terminal lock;
  `Frame::pictures` and `pictures::send`. **The viewer calls neither yet**:
  the first story that shows a picture wires them into the loop, and is
  stressed for it.
* After a transfer was cut off none begins until 100 ms have passed without
  a cut: a slow line was filled with pictures begun and thrown away.
* The terminal is taken to keep 64 MB of PNG and 160 MB of pixels; kitty
  drops pictures by itself above some 320 MB of pixels, and does not say so.
* A write that failed is recovered from: what was cut off is ended, and what
  could not be deleted is deleted the next time.
* **Before a suspend the terminal's answers are waited for**, at most half a
  second: they would be typed at the shell. Keys typed meanwhile are
  dropped, and all requests made during one wait are for one stop. An answer
  that is slower still reaches the shell. A key that comes in the same
  instant as Ctrl-Z, as in a paste, is still carried out after `fg`, as
  before this story.
* For who makes the pictures: a terminal may report absurd cell sizes, up
  to 65535 pixels; set a limit there.

**Verified** 2026-12-26 by the orchestrator: the diff read; `xtask red` 22 of
23 (`4eb0cbd2` lacks an import and does not compile; `0d164a5e`, the next,
proves the same test); two opus reviews, thirteen defects, all mended but one
of an older kind (panic-in-a-frame, release 5); looked at in kitty 0.45.0 and
zellij 0.45.1 under Xvfb; the full `ci` at `92e1935e`.

**Still to be seen by Andreas** in his own kitty and zellij, when the first
picture is shown in a document.
