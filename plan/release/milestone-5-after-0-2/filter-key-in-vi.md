# The vi profile has a key for the lines that match

As a reader with the vi profile
I want `&` to ask for a pattern and show only the lines that match
so that I can do what the less profile can.

## Refinement

* **Decided** (Andreas, 2026-12-26, P121): yes; low priority. The key is `&`, as in `less`. It is
  free in the vi profile and in the base bindings (checked 2026-12-26), and vim's own `&` repeats a
  substitution, which a viewer has not.
* The command is there: `prompt.open kind=lines` (filter-key-asks).
* An empty line gives the whole file back, by empty-filter-line-shows-the-whole-file, which goes first.
* The emacs profile is not part of this: nothing was asked.

## Acceptance criteria

- [ ] `&` in a document in the vi profile opens the prompt, and Enter shows the lines that match, as
      in the less profile.
- [ ] The tests that no shipped binding is taken twice, and that each is a safe key, pass.
- [ ] `docs/user-guide.md` says it; `docs/keys.md` is generated again.

## Execution notes

* **Crates:** pathlamp-keymap. **Split roles** (P100). Low priority.
* **Points:** 1. **Model:** sonnet, both.
