# Prompts, panes and the history keep the same kind of place

As a reader who looks something up and comes back
I want Escape and Back to bring me where I was, also when the file has changed
so that looking something up costs me nothing.

## Refinement

* The second half of one-place-decided: the prompt's origin, the way back from a pane and the help, marks and the
  history. An estimate until that story is done.
* It should mend these of 0.7, which are tried first and closed with it if they hold: prompt-over-several-reloads,
  back-to-the-row-in-a-changed-file, lower-screen-keeps-cursor, prompt-over-a-record.

## Acceptance criteria

- [ ] One function brings each of these places over a reload; the others are gone.
- [ ] The four stories of 0.7 are tried: closed, or it is noted there what is left.
- [ ] one-walk-through-the-viewer passes a long run.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core, pathlamp-nav
* **Depends on:** follow-says-what-happened
* **Points:** 8. **Model:** opus (the main loop, source mapping); split roles
