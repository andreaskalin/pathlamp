# A digit typed where text is typed is a digit

As a user typing a command or a search
I want the digits I type to arrive
so that I can type `value=5`, a line number or a port.

## Refinement

* Bug found while building the external URL policy (2026-10-10):
  the key resolver takes `1`–`9` as the start of a count before any
  context sees them. In the `prompt` context, typing `a 5 b 0 7`
  gives the line `ab0`: the digits are swallowed. The same happens
  in `hints` (a label with a digit) and in `ask` (a `5` leaves the
  question open instead of answering no).
* **Rule** (`docs/command-signatures.md`, "Counts from the
  keyboard", written with this story): a digit that the context in
  effect binds as a single key, directly or through a `<char>` row,
  is that key and starts no count. No shipped profile binds a digit
  in `document`, `toc`, `dir`, `results`, `select` or `help`, so
  counts there are unchanged.
* A count already being typed stays a count: in `document`, `1 2 j`
  is still twelve lines. The rule is about the context in effect when
  the digit arrives.
* Where the rule lives: `Resolver::feed_one` in
  `crates/codeless-keymap/src/sequence.rs`.

* **As built (2026-10-10):** in `Resolver::feed_one`, a digit with no
  count pending starts a count only if the bindings in effect do not
  bind it (directly, through `<char>`, by fall-through or as a
  prefix). A count already pending goes on. Hint labels come from
  the alphabet `asdfghjkl` and hold no digit today; the rule is
  tested at the resolver. The lint lists a digit bound where counts
  are typed as information, not as an error (an existing test binds
  `1`–`8` as aliases and expects no errors).

## Acceptance criteria

- [x] In the `prompt` context, `keys.feed` of `a 5 b 0 7` gives the
      line `a5b07` (command prompt and search prompt).
- [x] A hint label holding a digit can be typed.
- [x] In `ask`, a digit answers no, as any other key.
- [x] In `document`, `5 j` still moves five lines and `1 2 j`
      twelve; `0` alone is still not a count.
- [x] A user binding of `5` in `document` makes `5` that key there;
      `keys.lint` says so, since counts starting with 5 are then
      gone in that context.
- [x] Property: for any context and any sequence of printable keys,
      the text that reaches a context whose `<char>` row inserts the
      key is the keys typed, in order.

## Execution notes

* **Crates:** codeless-keymap (sequence.rs, lint), codeless-tui only
  if the client pre-filters digits.
* **Commands:** none.
* **Depends on:** sequences, contexts.
* **Model:** sonnet.
