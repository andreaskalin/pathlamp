# An editor that dies does not leave the shell's terminal raw

As a reader whose editor crashed
I want my shell as it was when I quit pathlamp
so that I need not type `stty sane`.

## Refinement

* **Found 2026-12-31** by a review, seen: an editor that makes the terminal raw and is killed; after `q` the shell has `-isig -icanon -echo`. Older.
* **Cause:** `take_over` (`crates/pathlamp-term/src/lifecycle.rs`) reads the settings anew after a foreground program and takes what it left for the shell's.
* **Settled:** after a foreground program the settings from before it are kept. After Ctrl-Z and `fg` they are read anew, as today.

## Acceptance criteria

- [ ] After an editor killed in raw mode, and after `user.run` of such a program, the shell's settings are those from before the viewer.
- [ ] Settings changed in the shell while the viewer was stopped are the ones given back.

## Execution notes

* **Crates:** pathlamp-term
* **Depends on:** lifecycle-half-entered
* **Points:** 2. **Model:** opus (terminal lifecycle); split roles
