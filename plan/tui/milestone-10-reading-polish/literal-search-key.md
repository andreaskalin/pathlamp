# A key for searching the text as typed

As a reader of code
I want a search for `foo(` that needs no backslash
so that I can search for what I see.

## Refinement

From the backlog, as it stood 2026-12-26:

* **A search for the text as typed, with a key of its own.** Andreas
  (2026-12-24, P110): `/` and `?` take a regular expression, as in `less`
  and vim; a literal search, for `foo(` without a backslash, gets another
  key. `search.start mode=plain` has it already; needed are a `mode` preset
  for `prompt.open kind=search` (a contract row), a prompt that says which
  it is, and an unmodified key in each profile. `less` changes the mode
  within the prompt with `ctrl-r`. Waits until 0.2 and 0.3 are done.

## Acceptance criteria

- [ ] A key without modifiers in each profile opens a prompt that searches
      the text as typed.
- [ ] The prompt says which kind of search it is.
- [ ] `n`, `N` and an empty line repeat the search in the same mode.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-keymap, pathlamp-tui.
* **Depends on:** nothing; a contract row for `prompt.open`, by the orchestrator.
* **Split roles** (P100).
* **Model:** sonnet.

## Adjusted (2026-12-31, against the code)

* **Read.** The core can do it: `search.start mode=plain` (the word is `plain`, not `literal`; **seen**, `literal` is refused). `n` and `N` repeat the last accepted search with its options (`repeat_search`, `commands/search.rs:545`), so they need nothing.
* What is missing is in the prompt: `mode` is refused for `kind=search` (`prompt.preset_kind`, `crates/pathlamp-tui/src/prompt.rs:541`; **seen**), and `prompt/search.rs:143` always starts with `mode: regex`. `pattern_of` (l. 47) escapes for a regular expression and must not run for text. A `/` opened over a search of the other kind must begin a new one (`open`, l. 65).
* **Free keys,** asked of `keys.effective` in the contexts document, help, results, link, toc and dir, in all three profiles: `a i s z A B C I J K O P Q U X ; ! @ $ ^ * ( ) + _ | ~ " \`. `&` is not among them (less has it, and vi gets it in 0.7's filter-key-in-vi).
* **Proposed: `s`, "search text".** It needs no shift and no AltGr on any keyboard. In less `s` saves a pipe to a file, which a read-only viewer has not; in vim it changes a character. `*` is better kept for vim's "the word under the cursor". less's own way, `ctrl-r` inside the prompt, can be added later.
* **0.5's approval-key** (one key approves a project's language server) needs a free key too: not `s`.

Acceptance criteria (replace):

- [ ] `s` in a document opens a prompt that searches the text as typed: `foo(` finds `foo(`, `a.b` does not find `axb`. Matches show while typing, as with `/`.
- [ ] The prompt begins with `text: `, and `/` and `?` as today.
- [ ] `n`, `N` and `enter` on an empty line repeat the last search in its own mode. `esc` gives the place back.
- [ ] `prompt.open kind=search mode=plain direction=backward` works; it has no key.
- [ ] No text typed here is refused as an invalid pattern, also a lone `(`.
- [ ] The label is in `labels.toml`, `docs/keys.md` is generated, and `docs/user-guide.md` says it.

* A line from the history of searches is taken in the mode of the prompt that is open; the history is shared, as today with find.
* **Crates:** keymap, pathlamp-tui; core only for tests. **Contract:** `mode?` also for `kind=search`. **Split roles:** no. **Points:** 2. **Model:** sonnet.
