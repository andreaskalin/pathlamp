# `/` and `?` take a regular expression, as in `less` and vim

As a reader used to `less` and vim
I want `/foo.*bar` to be a pattern
so that I can search as I do there.

## Refinement

* **Found 2026-12-24** by the review of search-repeats-as-less: the prompts
  start a search with `mode` `plain`, the default of `search.start`; no decision
  says so. In `less` 668 and vim 9.1 `/foo.bar` also finds `fooXbar`. Where
  Andreas has not said otherwise, `less` and vim behaviour is what he wants; he
  was told on 2026-12-24 that this is filed, and may still prefer plain text.
* The price: `foo(` must be typed `foo\(`, as in `less`. While a pattern is
  typed it is often not valid yet (`foo(`, `[a`): the last valid one stays shown,
  and Enter says what is wrong and leaves the prompt open.
* **Decided by Andreas, 2026-12-24 (P110): yes, a regular expression.** A literal
  search is in the backlog, with a key of its own.
* Settled by the orchestrator: only the two prompts change; `search.start` stays
  `plain` by default. The project search prompt keeps its `mode` preset, and the
  panes' find and filter stay as they are. A pattern with no special character
  is searched for as plain text, so that a long paste stays cheap
  (budgets-on-slow-macs). Smart case ignores escapes such as `\S`, as it does.

## Acceptance criteria

- [x] `/` and `?` search for a regular expression, in every key profile, and `n`,
      `N` and an empty line go on with it.
- [x] A pattern that is not valid while it is typed, and at Enter, as above.
- [x] Plain search is reachable by command (`search.start mode=plain`), and the
      user guide, the key sheet and the descriptions are true.
- [x] A paste of 64 KiB stays within the budget it has.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* Red: `search_pattern.rs` and `search_pattern_unfinished.rs`
  (pathlamp-tui). Already right: `search_pattern_guards.rs` and
  `paste_pattern_budget.rs`; `+/PATTERN` is in `open_at.rs` (pathlamp).
  No existing test is expected to change.
* `less` 668 on `foo(`: nothing while typing (with `--incsearch` the
  highlights go, the view stays); Enter says `Invalid pattern (press
  RETURN)` and ends the prompt. vim 9.1: `(` is text, `foo\(` is its
  unfinished one: the view goes back to the start while typing, Enter says
  `E54` and ends the prompt. The tests follow the story instead: the
  prompt stays open.
* Trap, met in a trial: the refusal must not be made with `text.search` on
  the current path, which cannot read the help document; `help.rs` and
  `pane_close_place_cases.rs` then fail.
* **For a decision, not tested:** what a pasted pattern costs has no bound.
  In a release build, on a document of 350 KiB, 65,520 bytes of
  `a.b c+ (d) [e] f? g|h ^ $ ` repeated ran for more than 200 s by
  `search.start mode=regex` (stopped); 16,640 bytes of it took 18 ms. The
  plain search of today answers in under 1 ms, so a paste at `/` would
  newly reach this. Pasted prose, READMEs and source files took 200 ms at
  most.

## Settled by the orchestrator after the tests (2026-12-24)

* **A line of more than 1 KiB at `/` or `?` is searched for as text**: it is a
  paste. A pasted pattern had no bound (64 KiB of special characters: more than
  200 s in a release build). The user guide says it. `search.start mode=regex` by
  command does what it is told.
* **A `{` that begins no repetition is text**, as in vim; `less` 668 calls it an
  invalid pattern (tried). In source code it is typed often: `fn main() {`
  and `{x}` are searched as typed; `a{2}`, `a{2,}`, `\p{L}` and `\x{41}` are what
  they are. For every `mode=regex`.
* **A match stays within its line**, as in `less` (tried: `foo[^z]bar` and `foo\s`
  do not reach the next line) and vim, unless the pattern names
  a line feed itself (`\n`, or a line feed in it, or `(?s)` with a dot): `[^x]`,
  `\s`, `\W` and the like do not match the end of the line. For every `mode=regex`
  in a document; the tree search does so already or is made to.
* Enter on a pattern that is not valid leaves the prompt open with the line as
  typed, unlike `less` and vim, which end it: the reader can correct it.
* **Points:** 5 (3 before this).

## Test writer's notes on the settled points (2026-12-24)

* Red: `pattern_braces.rs`, `pattern_within_a_line.rs` (pathlamp-search),
  `search_pattern_lines.rs`, `search_pattern_paste.rs` (pathlamp-tui).
  Already right: `pattern_guards.rs`, `pattern_cost.rs`,
  `search_pattern_paste_guards.rs`, and `paste_pattern_budget.rs`, whose
  reference is now a paste of prose.
* Existing tests that pin the old behaviour and are to change:
  `patterns_that_can_match_a_newline_are_not_line_bound` (`lib.rs`; its
  `a\sb`, `[^a]`, `\s*x`, `\W`), `a_pattern_that_can_match_a_newline_finds_a_match_across_lines`
  (`tree.rs`), and `a_pattern_that_matches_a_newline_finds_its_match_across_lines`
  (`search_max_file_size.rs`, pathlamp-core).
* `fn main() {` is a valid pattern with the brace as text, but `()` is an
  empty group, so it finds `fn main {` and not `fn main() {` (vim would:
  `(` is text there). Typed as `fn main\(\) {` it does.
* `a{,3}`: the `regex` crate refuses it; vim 9.1 reads it as text, `less`
  668 as `a{0,3}`. The tests take text.
* **For a decision, not fixed by a test:** `$` matches only before a LF, so
  in a CRLF file `\s+$` finds trailing blanks today only because `\s` takes
  the CR; kept within the line it finds none, unless `$` also matches before
  a CRLF.

## Settled again (2026-12-24)

* **An empty pair of parentheses is text** in every `mode=regex`: `fn main() {` and
  `foo()` find what is typed (vim takes parentheses as text; `less` does not). An
  empty group is of no use to a search. Parentheses around something are a group.
* A repetition is `{n}`, `{n,}` or `{n,m}` in digits, after something to repeat;
  every other `{` is text: `a{,3}`, `{2}` at the start, `a{ 2 }`.
* Lines end at LF, CRLF and a lone CR for `.`, `^`, `$` and the classes, as the
  document's lines do: `\s+$` finds trailing blanks in a file with CRLF too.
* A line end is named by `\n`, `\r`, the character itself, `\x0A` and the like,
  alone or in a class, and by `(?s)` with a dot. A range or a class that only
  contains it does not name it. In a pattern that names one, `\s` and `[^x]` still
  stay within the line.
* The orchestrator changed the three tests that pinned the old rule, two of them to
  a `\n` in the pattern.

## Implementer's notes (2026-12-24)

* The rules are in `pathlamp-search/src/pattern.rs`: a pass over the pattern
  puts a backslash before each `{` and `()` that is text, the `regex-syntax`
  tree of the result gives the errors and the classes, and the line ends are
  taken out of each class that does not name them. It is compiled in the
  `regex` crate's CRLF mode, which has the anchors and the dot right.
* The session keeps one `mode`, so the prompt starts it with `mode=regex` and
  gives `search.update` a line of more than 1 KiB with its special characters
  escaped. A regular expression that is only text, escapes included, is searched
  for as the plain search does it, so a paste costs what it did.
* Enter on a line that `search.update` found not valid asks
  `pathlamp_core::pattern_fault` for the message, which needs no document; it is
  no command, like `repeat_search`.
* The message of a pattern error is now one line (`unclosed group (at byte 3)`),
  without the drawing of the pattern: the status line has one row.
* An end of a range names a line end too (`[\n-\r]`); one inside it does not.
* `()?` repeats the `)` only, as in vim, where both are characters.
* `\r$` finds nothing in a file with CRLF now, since `$` is before the CR;
  `\r` finds the lines.
* A pattern that names a CR reads a file whole in the project search, so it is
  found across a lone CR as well.
* After the review: the line ends are now taken out of a class in the syntax
  tree, and the tree is translated and written out by `regex-syntax`, so
  nothing is written in the syntax of a class by hand and `[:space:]` cannot
  become another class. What is compiled is thus free of flags. It costs about
  0.2 ms for a pattern with a `\w`.
* `{0}` and `{1}` are found in the tree, which knows what is before them
  (`\pL{1}`, `\x41{1}` and `]{1}` look alike as strings); the pattern is then
  read once more with a backslash there. `x{1}+` repeats the `}`.
* Left as they were: with `(?x)`, an operator after a space at the start is an
  error; and smart case counts the capital of `\pL` and of `(?P<name>`.

## Review before the merge (2026-12-24): to correct, red tests first

An opus review: 330,000 random patterns, and `less` 668 and vim 9.1 beside it.

1. **`[:space:]` and `[:digit:]+` change their meaning** (a single bracket: a set of
   characters): wrapped once more they become a POSIX class. For every
   `mode=regex`.
2. **A `*`, `+` or `?` with nothing before it to repeat is text**, as a `{` is, and as
   in vim: `/*`, `/**bold**`, `/+x`, `(*p)`, `a|*b`.
3. **`{0}` and `{1}` are text**, as they repeat nothing of use: `"{0}"` and `{{0}}` are
   typed in source code; `{0,}`, `{0,3}` and `{1,}` are repetitions.
4. **A class that has every character**, `[\s\S]`, is the usual way to say "across
   lines": it names the line ends.
5. The user guide: `/^$` and other patterns that match no character find nothing
   (search-finds-empty-lines); the line is that of the file, not the one drawn; the
   project search takes text unless it is asked for a pattern; the pattern for a
   word and for a call with something in the parentheses, as examples.

**Stories of their own:** search-does-not-freeze (before 0.2.0 is published),
search-finds-empty-lines. **Left:** a script's `search.start` under an open prompt
makes the prompt's search plain.

**Settled after the tests (2026-12-24):**

* `{0}` and `{1}`, with leading zeros too, are text after a character that is
  typed as itself. After a class, a dot, a group or an escape such as `\d` they
  repeat: `[a-z]{1}` and `^\d{1}:` stand in patterns that people copy.
* A run of `*`, `+` and `?` where there is nothing to repeat is text as a whole:
  `**bold**` finds the first two asterisks. (vim 9.1 calls that one an error;
  the rest is as in vim.) After `^` there is nothing to repeat: `^* item`,
  `^+added`. `(?` begins what it begins and is never text.
* `\p{Any}` stays within the line; point 4 is about classes in brackets.
* The orchestrator changed the two tests that pinned the old behaviour.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 17 of 17 in two runs.
Full `xtask ci`: 909 groups of tests passed, and every step; it ended with an error
for a directory that a new test left in the temp directory now and then, corrected
(15 runs, none left) and not followed by another full run. An opus review compared
it with `less` 668 and vim 9.1; its findings were corrected red tests first, and the
two that remain are stories: search-does-not-freeze, before 0.2.0 is published, and
search-finds-empty-lines. The orchestrator changed five older tests.
