# How diagrams, mathematics and images are drawn

As the maintainer
I want a study that compares drawing diagrams and formulas as text with rendering them as images
so that the rest of the milestone is built on what was tried, not on a guess.

## Refinement

From the backlog, as it stood 2026-12-26:

* **Mermaid diagrams and mathematics.** markless carries typst, resvg
  and a mermaid renderer as unconditional dependencies. They depend on
  images, above.
* **Images** in the terminal (kitty graphics, sixel). Waits because
  images need zellij 0.45.0 or later on the remote host, do not work
  over mosh, and the usual library links a C library by default. The
  first release shows `[image: alt]` with a link. The layout has an
  image renderer interface so this can be added without redesign.

* **Andreas, 2026-10-27:** graphic rendering is wanted in the end, so
  text is chosen only if it is the shorter path to mermaid. No mermaid
  on a terminal without image support is acceptable.
* The backlog says the layout has an image renderer interface. A search
  of `crates/` for it on 2026-12-26 found none: the study says what the
  layout, the model and the terminal crate need, as contract changes.
* To compare: the renderers for mermaid and for TeX (what they cover,
  licence, size, compile time, C dependencies, maintenance), starting
  from the crates in `docs/research/markless.md`; the terminal
  protocols through zellij, ssh and et, from
  `docs/research/terminal-compatibility.md`, section 7.
* The architecture's hard rules hold: no C dependency without default
  features, nothing downloaded, escape sequences only from
  pathlamp-term, no command holds the main loop. A diagram or a formula
  is hostile input: limits on time, memory and size.
* A renderer whose output a browser can show too (SVG) is worth more:
  the web client comes later.

## Acceptance criteria

- [x] A note in `docs/research/` compares the ways, with measured sizes,
      times and licences, and recommends one each for mermaid, TeX and
      images.
- [x] At least one mermaid diagram and one formula are drawn by a
      throwaway program in kitty, directly and through zellij 0.45 or
      later; the note says what was seen.
- [x] The contract changes needed are listed for the orchestrator.
- [x] The other stories of this milestone are rewritten, put in order,
      split where they exceed 8 points, and given new points.

## Execution notes

* **Crates:** none; a throwaway program outside the workspace.
* **Depends on:** nothing.
* No behaviour.
* **Model:** opus.

## As done

* The note is `docs/research/diagrams-maths-images.md`. In short: mermaid
  as text with `vt-mermaid`, later also as pictures with `mermaid-svg`;
  TeX as pictures with `mathra` and `resvg`; images with `image`; the
  kitty protocol written by `pathlamp-term`, not by ratatui-image.
* A flowchart, a block formula and an inline formula were seen in kitty
  0.45.0 and in zellij 0.45.1, on a virtual screen, also scrolled, under
  a popup, and after suspend, resume and quit.
* The backlog was wrong: there is no image renderer interface in
  `crates/`.
* The contract changes are listed in the note, under "How it fits the
  code", and per story as **Contract**.
* The three provisional stories became nine, and the milestone went from
  27 to 51 points. New are the terminal side, telling formulas from
  prices, switching to the source, and mermaid as pictures as well.
* Not tried: a real screen, ssh, et and mosh, resizing.
* **Verified** by the orchestrator, 2026-12-26: the note and the stories
  read, the screenshots of kitty and of zellij looked at.
