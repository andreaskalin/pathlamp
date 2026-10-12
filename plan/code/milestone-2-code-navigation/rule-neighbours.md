# Rules that look at the neighbours of a name

As a reader of Rust, Go and Julia
I want constants in the outline, and calls through a path among the
references
so that `const MAX: usize` is found like a function is, and a search
for the uses of `new` finds `Point::new(..)`.

## Refinement

* Found by scope-symbols (2026-10-12, its "As built"): some syntaxes
  give a name the same scope where it is defined and where it is used
  (Rust's `constant.other` on `MAX` in `const MAX` and in `MAX + 1`),
  and some give a name no scope of its own at all (`new` in
  `Point::new(..)`). A rule that has only `scope` and `within` cannot
  tell these apart, so the shipped Rust file finds no constant and no
  path call. In this repository that is two constants missing from
  `commands/doc.rs`'s outline, and `Command::new` missing from the
  references of `xtask/src/red.rs`.
* **Proposed addition to the rule format (P50; for Andreas with the
  rest of P50):** two optional keys on a rule, `after` and `before`,
  each a list of literal texts. The rule holds only if the nearest
  stretch before (after) the name on the same line that is not white
  space has one of the texts. Example:

  ```toml
  [[definition]]
  scope = "constant.other"
  kind = "constant"
  after = ["const", "static"]

  [[reference]]
  scope = "source.rust"            # the name has no scope of its own
  kind = "function"
  after = ["::"]
  before = ["("]
  ```

  Nothing else is added: no regular expressions, no look across
  lines, no negation. A rule without the keys means what it meant.
* A name is still one stretch or touching stretches that select the
  same rule, and still never crosses a line, so the result through
  `Checkpointed` equals a cold pass (scope-symbols' property test is
  extended to a rule file that uses both keys).
* A rule on a base scope (`source.rust`) is only sound with `after` or
  `before`; a rule file with such a rule and neither key is an error
  that names the line.
* Rule files brought up to date: `rust` (`const`, `static`, path
  calls), `go` (`const`), `julia` (`const`), and any other of the
  twelve where it is a line or two (say which in "As built"). Python's
  module constants are out of scope: nothing stands beside them.
* The cost: the pass keeps the previous stretch's text; measure the
  highlighting of the large Rust text scope-symbols measured (782 ms
  without rules, 802 ms with) and report it.

## Acceptance criteria

- [x] The Rust fixture of scope-symbols yields its `const` as a
      `constant` definition, and no definition for a use of that name;
      its path call `Point::new(..)` is a `function` reference named
      `new`. The fixture's header no longer lists them as not found.
- [x] A Go fixture's `const Limit = 10` and a Julia fixture's
      `const LIMIT = 10` are `constant` definitions; their uses are
      not.
- [x] `after` and `before` each hold only for the nearest stretch on
      the same line that is not white space; a name first or last on
      its line fails a rule that has the key. A test for each.
- [x] A rule on a language's base scope with neither key fails to
      parse, with an error naming the line.
- [x] Property test: for any chunking of a fixture's lines in any
      order through `Checkpointed`, with a rule file using `after`
      and `before`, the symbols equal those of one cold pass.
- [x] Every shipped rule file still parses, and the fixtures of
      scope-symbols yield what they yielded, plus only what this
      story adds.

## Execution notes

* **Crates:** codeless-highlight (`rules.rs`, the pass in
  `syntect.rs`, `rules/*.toml`).
* **Commands:** none.
* **Depends on:** scope-symbols.
* **Model:** sonnet.

## As built (2026-10-12)

* `after` and `before` in `rules.rs` (`Selection`, `Rules::choose`)
  and the pass (`syntect.rs`: a line's stretches are kept until the
  line ends, `find_names`). A neighbour is the nearest stretch on the
  line whose trimmed text is not empty; the texts compare exactly.
  A base scope is one whose first atom is `source` or `text`.
* **A rule with the keys is put to each stretch on its own**, and
  touching stretches that resolve to the same rule are then one name:
  grouped first, a rule on `source.rust` would make `Point::new(` one
  name. The rule-file comment says to use the keys for a name of one
  stretch.
* Rule files changed: `rust` (`const`, `static`; a call through a
  path, also after a turbofish) and `julia` (`const`, on the base
  scope, since a rule on `meta.generic-name` shadowed the names of
  functions). Go needed nothing: its syntax tells a constant's
  declaration from its uses already. The other nine are as they were.
* Still not found: `static mut` (the word before the name is `mut`),
  and a path call split over two lines. Every `x::y(..)` is a function
  reference, `Arc::new` included.
* On this repository: `commands/doc.rs` 48 definitions (`STDIN`,
  `SNIFF_BYTES` are in) and `xtask/src/red.rs` 20 (`USAGE`), with
  `Command::new` among the references.
* Cost: 782 ms without rules, about 815 ms with (805 before) for
  14 770 lines of Rust.
* Mutants on the diff: 41, none missed.

