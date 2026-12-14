# A minified file opens formatted

## Refinement

As a reader opening what a program wrote on one line
I want it formatted without asking
so that I read structure by default, and an indented file is left as
its author wrote it.

* Split off view-format-command on 2026-12-14. Andreas, 2026-12-13:
  formatted on its own only when the file is minified, never an
  already indented file.

## Adjusted (2026-12-14, against the code)

* **What exists and is reused.** The options `format.auto`
  (`minified` | `always` | `never`) and `format.auto_min_line` are
  registered by view-format-command. Options reach the viewer in
  `crates/pathlamp-tui/src/view.rs` where the others are read
  (`config.get name=view.wrap` and its neighbours, then
  `set_wrap_lines`, in `follow_config`); the view picks up a new document in `follow`
  (same file), where `wrap_lines` gets its start value from the
  option: the start value of formatting is decided at the same
  place. `pathlamp_data::Plan::longest_split_line()`
  (format-json-plan) is the measure.
* **What the story got wrong or left open.**
  * **"A line too long to read" is not enough.** An indented file with
    one long string (a hash, a description) would be reformatted, and
    its indent changed to two spaces, for nothing. The rule (question
    13 in [notes.md](notes.md)): a file is minified when some line is
    longer than `format.auto_min_line` **and** formatting splits that
    line into two or more rows. "The whole file on one line" needs no
    rule of its own: such a file splits, and is longer than the
    threshold or short enough to read.
  * **The default, 200 bytes, is to be checked, not assumed.** The
    story runs the rule over real files (a `Cargo.lock`-like or
    `package-lock.json` file, a compact API answer, a GeoJSON file
    whose coordinate arrays are long lines in an indented file, an
    indented file with a long string) and writes the lengths and the
    outcome into [notes.md](notes.md) and the reason into the option's
    description.
  * **The reader's choice wins.** `format.auto` gives the start value
    for a document the reader has not toggled; `view.format` after
    that holds as view-format-command says. A change of the option at
    run time (`config.set`) applies to documents shown afterwards and
    to the one shown if it was not toggled.
  * **Invalid text opens as written, with the message once**, when
    the file would have been formatted (by extension, or `always`):
    `not formatted: invalid JSON at <line>:<col>`. A text file that is
    only looked at because it starts with `{` or `<` (question 6)
    opens without a message when it is not valid: it was never
    claimed to be JSON.
  * JSON Lines falls under the same rule: a log of long records is
    "minified", a log of short ones is left alone.
* **Files touched:** `crates/pathlamp-tui/src/view.rs` (`follow`, the
  options read), `format.rs`; `crates/pathlamp-core/src/format.rs`
  only if the measure is kept beside the plan;
  `crates/pathlamp-config/src/lib.rs` for one thing only: the "Not
  yet in effect." of the two options goes, and the measured reason
  for the default comes in; fixtures under
  `fixtures/data/` (new directory: say what each file is in
  `fixtures/MANIFEST.md`); `crates/pathlamp-tui/tests/format_auto.rs`
  (new); `docs/user-guide.md`.
* **Split roles:** no.

## Acceptance criteria

- [ ] A one-line JSON file longer than `format.auto_min_line` opens
      formatted (`view.info`'s `format.formatted` is true with no
      command given); an indented JSON file opens as written.
- [ ] An indented file with one line longer than the threshold that
      is a single string opens as written.
- [ ] `format.auto = never` opens the one-line file as written;
      `always` opens the indented file formatted; a short one-line
      file opens as written under `minified`.
- [ ] `view.format enabled=false` on an automatically formatted file
      shows the original, and it stays so after `doc.reload`.
- [ ] An invalid one-line `.json` file opens as written with the
      message; a text file from standard input that starts with `{`
      and is not JSON opens with none.
- [ ] The measured lengths of the fixture files and the chosen default
      are in [notes.md](notes.md).

## Execution notes

* **Depends on:** view-format-command.
* **Points:** 3.
* **Split roles:** no.
* **Model:** sonnet.
