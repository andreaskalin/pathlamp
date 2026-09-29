# Line editor

As a keyboard user
I want emacs-style editing in the command and search prompts
so that typing and correcting what I type feels like a shell, in the
vi profile as much as the emacs one.

## Refinement

* One new command, `prompt.edit action=<name> [text]`, carries every
  editing operation: `insert`, `delete_char`, `delete_word_back`,
  `move_char`, `move_word`, `kill_line`, `kill_to_start`, `yank`,
  `transpose`. A single command keeps the contract's footprint small
  and lets any profile bind the same actions to different chords with
  no new command per binding.
* State is `{ text, cursor, kill_ring }`, kept in `codeless-tui`'s
  client state (view state belongs to the client,
  `docs/architecture.md`, "Views and clients") and built on
  `tui-input` 0.15.5: its `InputRequest` variants map onto
  `prompt.edit`'s actions one to one, since the prompt is always a
  single line. `rustyline` and `reedline` were ruled out because they
  own the terminal and cannot live inside a ratatui frame
  (`research/web-and-navigator-ux.md`, B5).
* Editing moves by grapheme, not byte, using `codeless-text`'s
  grapheme iteration, so combining characters and wide glyphs are
  never split (`research/terminal-compatibility.md`, section 8).
* A prompt-kind-scoped history (one ring for the `:` command prompt,
  a separate one for `/` and `?` search) is recalled with up/down;
  recall replaces the line and cursor wholesale, it does not merge
  with in-progress edits.
* Printable keys with no other binding in context `prompt` fall
  through to `prompt.edit action=insert text=<char>`, so every
  keystroke is still a command string and nothing is handled as a raw
  key check (`docs/architecture.md`, "One command API for
  everything").
* Out of scope: incremental reverse search of prompt history;
  multi-line input; persisting history
  across restarts (search history persistence is `search/milestone-2`,
  a different history).

## Acceptance criteria

- [ ] `dispatch("prompt.edit", {action:"insert", text:"nav.back"})`
      followed by `move_word direction=back` twice and
      `kill_line direction=forward` leaves the text and cursor at the
      expected position, read back from the prompt state.
- [ ] `kill_line` followed by `yank` restores the killed text at the
      cursor.
- [ ] `move_word` and `delete_word_back` treat a run of Unicode
      combining characters as one grapheme, not one code point.
- [ ] Recalling history with up/down replaces the current line
      wholesale; a subsequent `insert` edits the recalled line, not a
      mix of the two.
- [ ] Property test: for any sequence of `insert` and `delete_char`
      actions, the cursor stays within `0..=text.len()` in graphemes.

## Execution notes

* **Crates:** codeless-core (`prompt.edit` handler), codeless-tui
  (state built on `tui-input`).
* **Commands:** prompt.edit (new).
* **Depends on:** none.
* **Model:** sonnet.
