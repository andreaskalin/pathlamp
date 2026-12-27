# A directory list that honours ignore files does not hold the viewer

As a reader who has a script list the directories of a clone
I want `fs.list` with `ignore=true` not to read ignore files on the main loop
so that the viewer goes on whatever the project's ignore files hold.

## Refinement

* **Found 2026-12-27** by the tests of tags-and-ignores-in-bounds; older. `fs.list` answers on the main loop, and with
  `ignore=true` it reads there the ignore files of the directory and of all above it. Within the limits of that story they
  cost up to about 0.5 s to compile and mostly under 2 ms for each name, in a release build (estimated from measurements of
  the rules alone), and a file whose lease is kept two seconds.
* `dir.open` and the preview do not honour ignore files and are not concerned.
* **To settle:** `fs.list` with `ignore=true` becomes a job, which changes the command's contract; or the rules of a directory
  are kept between calls; or smaller limits hold for a list.

## Acceptance criteria

- [ ] While `fs.list` with `ignore=true` lists a directory whose ignore files are at the limits, or leased, the main loop
      answers other requests within a frame or two.
- [ ] What it lists is as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-fs. **Split roles** (P100). After tags-and-ignores-in-bounds.
* **Points:** 2. **Model:** opus.
