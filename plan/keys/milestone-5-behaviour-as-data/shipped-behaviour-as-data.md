# The shipped profiles carry their whole behaviour

As a reader who copies a shipped profile
I want everything it does to be in the file
so that I can change any of it.

## Refinement

* Step D of P135, the last story: the rules that are left in the code move to the shipped files, as far as the study found it sensible.
* What stays in code is listed: sanitising, read-only, no blocking of the loop and the other hard rules are never configuration.
* Points are a guess until the study is done.

## Acceptance criteria

- [ ] No rule from the list of rules-worth-an-option is left in the code alone, but for those the study names.
- [ ] Random walks give the same in the three profiles before and after.
- [ ] The user guide shows how to copy a shipped profile and change it.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui.
* **Depends on:** what-ends-a-state.
* **Model:** opus (a contract change).
* **Points:** 8, an estimate of 2026-12-30, before the adjustment against the code.
