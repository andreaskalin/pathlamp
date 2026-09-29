# Contexts

As a keyboard user
I want the same key to do different things in the document, the
directory pane or a search prompt
so that navigation keys stay short instead of needing a modifier for
every pane.

## Refinement

* Context enum: `document`, `toc`, `dir`, `results`, `prompt`,
  `hints`, `select` — exactly the list in `docs/architecture.md`'s
  Keys section; no others are invented here.
* Each lookup context has an explicit fall-through: a miss in the
  active context retries in `document` before giving up.
* `prompt`, `hints` and `select` do not fall through to `document` —
  typing free text into a prompt or a hint label must never
  accidentally trigger a document command. Only `toc`, `dir` and
  `results` fall through.
* The context stack is a stack, not a single current value: opening a
  pane pushes its context, closing it pops back to whatever was
  active before, so `document` under an opened `toc` resumes exactly
  as it was.
* Resolution asks the trie of the top-of-stack context first, then
  walks the fall-through chain; it never searches a sibling context
  (e.g. `dir` never falls through to `toc`).
* Out of scope: which client action pushes or pops a context — that is
  a pane/view concern for the `tui` track. This story only models the
  stack and the lookup order.

## Acceptance criteria

- [x] A binding present only in `document` resolves when looked up
      from `toc` (fall-through).
- [x] The same lookup from `prompt` does not fall through and reports
      unbound.
- [x] Pushing `dir` then popping it restores `document` as the active
      context.
- [x] A binding present in both `dir` and `document` resolves to the
      `dir` binding while `dir` is active (nearest wins, no
      fall-through needed).
- [x] Property test: for any balanced sequence of push/pop operations,
      the context stack returns to its starting state.

## Execution notes

* **Crates:** codeless-keymap.
* **Commands:** none.
* **Depends on:** notation, sequences.
* **Model:** sonnet.
