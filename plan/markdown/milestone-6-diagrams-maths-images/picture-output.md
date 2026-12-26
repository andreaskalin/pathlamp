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

## Acceptance criteria

- [ ] The bytes of a frame with a picture that is new, moved, cut at the
      top, at the bottom and at both sides, and gone, follow the rules.
- [ ] A frame with the same pictures as the one before writes no graphics
      sequence.
- [ ] Quit, a panic, SIGTERM and Ctrl-Z each delete every placement before
      the alternate screen is left; after `fg` the pictures come back
      (PTY tests).
- [ ] While a picture of 3 MB is sent to a slow terminal, a key is
      answered in the next frame.
- [ ] With `images` at `none` not one byte of the protocol is written.

## Execution notes

* **Crates:** pathlamp-term.
* **Depends on:** picture-capability.
* **Commands:** none; seen through mathematics and images-in-the-terminal.
* **Split roles** (P100). Changes the loop's work per turn: stress.
* **Model:** opus.
