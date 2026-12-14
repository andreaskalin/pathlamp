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

- [x] A one-line JSON file longer than `format.auto_min_line` opens
      formatted (`view.info`'s `format.formatted` is true with no
      command given); an indented JSON file opens as written.
- [x] An indented file with one line longer than the threshold that
      is a single string opens as written.
- [x] `format.auto = never` opens the one-line file as written;
      `always` opens the indented file formatted; a short one-line
      file opens as written under `minified`.
- [x] `view.format enabled=false` on an automatically formatted file
      shows the original, and it stays so after `doc.reload`.
- [x] An invalid one-line `.json` file opens as written with the
      message; a text file from standard input that starts with `{`
      and is not JSON opens with none.
- [x] The measured lengths of the fixture files and the chosen default
      are in [notes.md](notes.md).

## Execution notes

* **Depends on:** view-format-command.
* **Points:** 3.
* **Split roles:** no.
* **Model:** sonnet.

## As built

* `crates/pathlamp-tui/src/format.rs`: `auto(session)` decides for the
  current document from `format.auto` and `format.auto_min_line`
  (`config.get`): `never` is `None`; a valid document is formatted under
  `always` or when `Plan::longest_split_line()` is over the threshold
  (strictly); an invalid one yields its `Format::Invalid` (the message,
  as written) under `always` or when the file says it is JSON by
  extension (`json`, `jsonl`, `ndjson`) or language, and nothing for a
  text that only starts with `{` or `[`. `follow_auto` re-decides after
  `config.set` for the document shown when the reader has not used
  `view.format` on it.
* `view.rs`: `follow` asks `auto` when another document is shown and
  starts it with `DocView::start_format` (so `enabled` is true, and an
  invalid text has `reason: invalid` and the message once);
  `format_chosen` is set by `view.format` and cleared when another
  document is shown, and keeps the reader's choice across reloads and
  option changes. `follow_config` calls `follow_auto`.
* The plan is made on the main loop at open, as `view.format` does;
  large files are format-large-job's.
* Options: "Not yet in effect." removed from `format.auto` and
  `format.auto_min_line` (with the reason for 200); `docs/configuration.md`
  and the user guide say how a file counts as minified.
* The existing `format_command.rs` tests start with `format.auto=never`,
  as they test the command on a document as written.
* Measurements (files in `fixtures/data/`, listed in
  `fixtures/MANIFEST.md`) are in [notes.md](notes.md) question 13: the
  default 200 is kept. Two findings: an indented GeoJSON file with one
  long coordinate line is formatted (pinned by a test; no threshold
  separates it), and a JSON Lines log of 173-byte records is left as
  written.
* Not tested black-box through `pathlamp`: the story asks for none; a
  text from standard input is tested as a file with no extension that
  starts with `{`, since a test cannot hold the real standard input.

**Orchestrator's check against real files (2026-12-14):** 400 JSON
and JSON Lines files under `~/devel` (no `node_modules`, `target`,
`.git`): 275 are one to three lines, nearly all over 200 bytes
(minified, formatted on opening); of the indented ones, the sampled
lines over 200 bytes were each one long value (a dependency string, a
permission list), which gives one row, so those files open as written.
