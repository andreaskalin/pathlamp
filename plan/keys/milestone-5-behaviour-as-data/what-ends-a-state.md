# What begins and ends a state is data

As a reader who writes my own profile
I want to say what ends a selection, a chosen link or a mode
so that those rules follow my profile and not the code.

## Refinement

* Step D of P135, after the study's yes. The rules of P132, P133 and P134 are of this kind.
* Events of a fixed set (a move, a click, the wheel, a jump, a reload) with the commands they run, as step C runs them.
* A rule that sets off itself has to end: a limit, reported.
* Points are a guess until the study is done.

## Acceptance criteria

- [ ] P132, P133 and P134 are written as data in the shipped files, with the same behaviour as before.
- [ ] A user's profile can change each.
- [ ] A circle of rules ends, and is reported.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui, pathlamp-core.
* **Depends on:** conditions-on-a-binding, several-commands-on-a-key.
* **Model:** opus (it touches the main loop).
* **Points:** 8, an estimate of 2026-12-30, before the adjustment against the code.
