# Symbols from scopes

As a reader
I want the definitions and references in a source file found from
the same scopes the highlighter already computes, by a small rule file
per language
so that every language the highlighter knows has an outline from the
first day, in pure Rust, and a language costs a few lines of data.

## Refinement

* The type: `Symbol` in `codeless-model` as `docs/architecture.md`
  (Symbols) gives it, with `SymbolKind` and `SymbolRole` enums,
  serialised in snake case, `extent` and nothing else optional. The
  pure extractor in `codeless-highlight` returns symbols with byte
  ranges of the text it was given (as `TokenSpan` does); the caller
  turns them into `Location`s, since the pure crate knows no path.
* **The rule file**, `crates/codeless-highlight/rules/<language>.toml`,
  embedded with `include_str!` and listed in a registry array as the
  key profiles are; the file name is the language id
  (`highlighted-languages`). Format:

  ```toml
  # rules/rust.toml: what a definition and a reference look like in
  # the scopes of the Rust syntax.
  [[definition]]
  scope = "entity.name.function"
  kind = "function"

  [[definition]]
  scope = "entity.name.struct"
  kind = "class"

  [[definition]]
  scope = "entity.name.type"
  kind = "type"
  within = ["meta.type"]          # only with one of these on the stack

  [[reference]]
  scope = "variable.function"
  kind = "function"

  [ignore]
  scopes = ["meta.use"]           # nothing under these is a symbol
  names = []                      # names that are never symbols
  ```

  Semantics, per stretch of text the syntect pass gives with its scope
  stack (before the stack is reduced to a `token.*` class): if any
  `ignore.scopes` entry is a prefix of any scope on the stack, the
  stretch is no symbol. Else the stack is walked innermost out; the
  first scope that some rule's `scope` is a prefix of selects, among
  the rules matching that scope, the first in file order whose
  `within` is empty or has an entry that is a prefix of some scope on
  the stack. The stretch's text, trimmed, is the name; touching
  stretches that select the same rule are one name (syntect may split
  a name at punctuation). A name that is empty, holds whitespace or a
  line end, or is in `ignore.names`, is dropped. `kind` must be one of
  the vocabulary; `scope` entries must parse as scopes; an unknown key
  is an error. The error names the file and line.
* Shipped at first: `rust`, `python`, `typescript`, `javascript`,
  `go`, `c`, `cpp`, `java`, `csharp`, `julia`, `shell`, `toml`. Each
  is tuned on its fixture until the criteria hold. The noisy cases
  the research found are the point of `within` and `ignore`:
  TypeScript's `entity.name.type` on every type reference, C++'s
  macros, awk's `if` and `for` (awk is `user-rules`' example).
* **One pass.** `SyntectHighlighter` gains the rules at construction
  (`with_rules`), and its highlighting call returns the symbols of the
  text beside the spans, from the same `parse_line` ops, so the
  highlighting job (`source-outline`) gets them for free. Whether that
  is a field of `Highlighted` (empty for a backend without rules) or a
  second method sharing the pass is the implementer's choice; the
  `Highlighter` trait is not a contract. Resuming from a `Checkpointed`
  state must give the same symbols as one cold pass: the property
  test below.
* `validate_spans`' counterpart for symbols: every range in bounds, on
  character boundaries, the text of the range equal to the name, in
  source order, no two definitions overlapping.
* Out of scope: reading rule files from disk (`user-rules`), the
  session store and the commands (`source-outline`), `method` as a
  kind the scopes cannot tell from `function` (tree-sitter,
  milestone 5), nesting.

## Acceptance criteria

- [x] A Rust fixture with three functions, a struct, an enum, a trait
      with one method signature, an `impl` with two methods, a `const`,
      a `macro_rules!` and a `mod` yields exactly those definitions,
      named, with kinds `function` (6), `class` (2), `interface`,
      `constant`, `macro`, `module`, in source order, each `location`
      at the first byte of the name; and the fixture's five call sites
      yield five `function` references.
- [x] A Python fixture with a module function and a class holding two
      methods yields four definitions (`function`, `class`, `function`,
      `function`); a TypeScript fixture with an interface, a class, a
      type alias, a function and ten type annotations yields exactly
      four definitions and no `type` definition for an annotation.
- [x] A Go, a C, a C++, a Java, a C#, a Julia, a shell and a TOML
      fixture each yield the definitions the fixture's comment header
      lists (names and kinds), and nothing else; the C++ fixture's
      `#define` is a `macro`, its class a `class`.
- [x] Every shipped rule file parses; a rule file with an unknown
      `kind`, a scope that does not parse, or an unknown key fails to
      parse with an error naming the line; a test asserts each of the
      three.
- [x] Property test: for any fixture text and any chunking of its
      lines, highlighting the chunks in any order through
      `Checkpointed` yields the same symbols, at the same offsets, as
      one cold pass over the whole text.
- [x] Property test: for any text of generated identifiers and
      keywords in Rust, every symbol satisfies the validation above
      (in bounds, on boundaries, text equals name, ordered, no
      overlapping definitions).

## Execution notes

* **Crates:** codeless-model (`Symbol`), codeless-highlight (the
  rules, the extractor, `rules/*.toml`).
* **Commands:** none (pure; `source-outline` exposes it).
* **Depends on:** highlighted-languages.
* **Model:** sonnet.

## As built (2026-10-12)

* **Two things the first criterion asks for are not found, and it is
  ticked without them** (the orchestrator's ruling; they are story
  `rule-neighbours`): a Rust `const` (its name has the scope of its
  uses), and a call through a path (`Point::new(..)`, where `new` has
  no scope of its own). The Rust fixture yields 11 of the 12
  definitions and five of six call sites; its header says so.
* Built: `Symbol`, `SymbolKind`, `SymbolRole` in `codeless-model`;
  `Rules::parse`, `shipped_rules()` and `rules/*.toml` (twelve
  languages) in `codeless-highlight` (`rules.rs`); the pass in
  `syntect.rs` puts each stretch's stack to the rules
  (`SyntectHighlighter::with_rules`; `new()` has none, so nothing
  pays yet); `Highlighted::symbols` (`SymbolSpan`, byte ranges);
  `Checkpointed::highlight_lines`; `validate_symbols`. `toml` is a
  dependency of `codeless-highlight` (parsing an embedded string).
* Rulings of the implementer, kept: the innermost scope that has a
  rule decides, and an outer scope is not tried when that rule's
  `within` fails; file order runs across `[[definition]]` and
  `[[reference]]`; a name never crosses a line; a TOML section is
  `meta.tag.table`, so `[profile.release]` is one section.
* **What the scopes cannot tell, per language** (each fixture's
  header and rule file says it too): Rust constants and path calls;
  Python module constants; TypeScript constructors; Go's package
  name, and struct, interface and named type are all `type`; a C
  prototype and a C++ member declaration are listed beside the
  definition, and `T()` and `p{..}` are false references in C++;
  Java's interface and enum are `class`, and the first enum constant
  is missed; Julia's module, `const`, short-form functions and all
  calls. A method is a `function` everywhere. Shell references
  include every external command.
* Seen on this repository: `commands/doc.rs` gives all 28 functions,
  its structs and `mod tests`, without its two constants;
  `xtask/src/red.rs` 19 definitions with `drop` twice and nothing
  saying whose.
* Cost: 782 ms without rules and 802 ms with them for 14 770 lines of
  Rust (release), under 3%.
* Mutants on the diff: 105, three survivors (a name's range after
  trimming, a stretch of several words, an array entry that is no
  string), each killed by a test.

