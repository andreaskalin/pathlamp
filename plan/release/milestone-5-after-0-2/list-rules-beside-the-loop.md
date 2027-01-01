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

- [x] While `fs.list` with `ignore=true` lists a directory whose ignore files are at the limits, or leased, the main loop
      answers other requests within a frame or two.
- [x] What it lists is as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-fs. **Split roles** (P100). After tags-and-ignores-in-bounds.
* **Points:** 2. **Model:** opus.

## As built (2026-12-31)

* `fs.list` with `ignore=true` is a job with the result `{entries}`; an error of `path` comes at once, and without `ignore` nothing changed (contract).
* The walk of a project is our own now (`Entries` in `crates/pathlamp-fs/src/walk.rs`) and asks at every entry whether to go on, also at those left out. It holds no directory open.
* `red` proven for f78cd606a, d174af3ef, 2e3677b2c and eb24b4af0.
* **Verified:** a fresh review compared the walk with the crate's on 3,500 random trees and stopped 38,000 walks at random places; the same files in the same order, and the time as before. While a list was held, other commands were answered in some 25 ms. Its finding, a line on files left out that was said again and again, is mended.
* **Known limits:** one ignore file is read and made ready to its end before the job looks whether it is cancelled. The walk was not run on Windows or macOS here.
