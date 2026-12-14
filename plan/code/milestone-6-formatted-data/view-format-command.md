# `view.format`: turn formatting on and off

## Refinement

As a reader
I want to turn formatting on and off
so that I read the structure when I want it and the original when I
want that.

* The draft of 2026-12-13 also had "formatted on its own when the file
  is minified": that half is [format-auto.md](format-auto.md) since
  the adjustment. Until it lands a file opens as written and
  `view.format` formats it.

## Adjusted (2026-12-14, against the code)

**Split on 2026-12-14**: the automatic part and its two options are
[format-auto.md](format-auto.md). This story is the command, the
plan's place in the session, and what the view says about it.

* **What exists and is reused.**
  * `crates/pathlamp-tui/src/wrap.rs` is the model: `view.wrap` is a
    client command registered with `registry.register_with_context`
    from `crate::view::register` (`view.rs`), with `enabled:
    Option<bool>` flipping when omitted, and
    `ViewState::set_document_wrap` (`view.rs`), which takes
    `cursor_place()`, changes `options`, calls `relayout()` and puts
    the view back with `show_place(line, Some(offset), top_line,
    rows)`. `view.format` does the same with `options.format`.
  * `DocView::options: LayoutOptions` holds what the document is laid
    out with; `layout_options()` hands it to the window's layout and
    measurer (`show_document!`), and `DocView::keep` compares it, so a
    changed `format` lays out and measures anew with no further work.
  * The view follows the session in `view.rs` (`pub fn follow`, around the
    `still` check): another document clears `block_modes` and resets
    `wrap_lines`; a new revision keeps them. The reader's choice of
    formatting goes there: cleared for another document, kept for a
    new revision, whose plan is asked for again.
  * `ViewState::set_message` and the message line (`status.rs`) carry
    "why not"; `InfoResult` (`view.rs`) is `view.info`'s result.
  * The core keeps per-document results in state slots of the
    registry: `Highlights` (`crates/pathlamp-core/src/highlight.rs`)
    for symbols, `Links` (`links.rs`); `Session::current_document`
    (`session.rs`) is how the client reads the document without a
    command. The plan gets the same: a slot `Formats` and an accessor.
* **What the story got wrong or left open.**
  * "`on`/`off` parameter" is `enabled?`.
  * **Who makes the plan.** It does not depend on the width, so the
    core makes it once for a document and revision: new
    `crates/pathlamp-core/src/format.rs` with the slot `Formats` and
    `Session::format(&mut self) -> Format` for the current document:
    `NotData`, `Ready(Arc<Plan>)`, `Invalid { offset, line, col,
    message }`; format-large-job adds `Pending { job }` and `TooLong
    { bytes }`. In this story the plan is made in the call
    (`pathlamp_data::plan`), kept until the document is closed or
    reloaded. The kind comes from `pathlamp_data::Kind::of(path,
    language, text)` for a `source` or `text` document; every other
    kind of document is `NotData`.
  * **Only the document area.** The directory pane's view is never
    formatted; with the focus there the command acts on the area's
    document.
  * **The status line** says `formatted` while the area shows rows: a
    word in the right part, after `follow` (`status.rs`'s order of
    what is dropped when the line is narrow: it goes with `follow`).
  * **Invalid text**: `view.format` returns `reason: "invalid"` and
    sets the message `not formatted: invalid JSON at <line>:<col>:
    <message>`; the view stays as written. The message is our own
    words and two numbers; no text of the file.
  * **`view.info`** gets an object `format`, not one field (question
    10 in [notes.md](notes.md)).
  * **Options.** This story registers all five `format.*` options in
    `crates/pathlamp-config/src/lib.rs` (`Options::builtin`) with the
    orchestrator's descriptions, so that later stories do not edit
    that file in parallel; `format.auto`, `format.auto_min_line`,
    `format.copy`, `format.max_line` and `format.outline_depth` are
    put in effect by format-auto, format-copy-source, format-large-job
    and format-outline, and say "Not yet in effect." until then, as
    `search.case` does.
  * **Plain output is never formatted** (`pathlamp render`, a pipe;
    question 7): `crates/pathlamp/src/render.rs` builds its own
    `LayoutOptions` and is not touched; one test says so.
* **Files touched:** `crates/pathlamp-core/src/format.rs` (new),
  `session.rs` (`Session::format`), `lib.rs`, where documents are
  closed and reloaded (`commands/doc.rs`, to drop the plan);
  `crates/pathlamp-config/src/lib.rs` and its `tests/options.rs`;
  `crates/pathlamp-tui/src/format.rs` (new: the command),
  `view.rs` (`register`, `DocView`'s choice, `follow`, `InfoResult`),
  `status.rs`; `crates/pathlamp-tui/tests/format_command.rs` (new);
  a black-box test in `crates/pathlamp/tests/` (`serve --headless`,
  `ctl view.format`, `ctl view.render`); `docs/user-guide.md` (a
  section "Formatted JSON and XML", with the known limits listed in
  [notes.md](notes.md)), `docs/configuration.md` if it lists options,
  `docs/commands.md` by `cargo xtask docs`.
* **Split roles:** no. The command changes options of the layout; it
  touches neither the mapping nor the main loop.

## Acceptance criteria

- [x] `view.format` flips, and sets with `enabled`, whether the
      document area shows a JSON document as rows; it returns `kind`,
      `enabled` and `formatted`. Tested through the dispatcher on the
      virtual client with `view.render`, and through `pathlamp ctl`
      against `serve --headless`.
- [x] The view stays on the place it showed when formatting is turned
      on and off: the cursor's source offset is on screen after each
      (a test with the cursor deep in a one-line file).
- [x] `view.info` reports `format` (`kind`, `enabled`, `formatted`,
      `reason?`) for a JSON document and no `format` for a markdown
      one.
- [x] Invalid JSON: `view.format` answers `formatted: false`,
      `reason: "invalid"`, the screen shows the file as written, and
      the message line names the line and column.
- [x] A document that is not data: error 1002 `view.not_data`. No
      client: 1006 `view.no_client`.
- [x] The choice holds across `doc.reload` of the same file and ends
      when another document is shown.
- [x] The status line says `formatted` while the rows are shown.
- [x] A search match and `view.cursor` in a formatted view land on
      the row that shows the match's offset (one test: the mapping
      seen from the command level).
- [x] `pathlamp render` of a one-line JSON file prints it as written.
- [x] The five `format.*` options exist with their defaults
      (`config.get`), and `docs/commands.md` has `view.format`.

## Execution notes

* **Depends on:** format-json-layout; the contract rows (`view.format`,
  `view.info`, the options) written by the orchestrator.
* **Points:** 5.
* **Split roles:** no.
* **Model:** sonnet.

## As built

* `crates/pathlamp-core/src/format.rs`: `Format` (`NotData`, `Ready`,
  `Invalid`, which also carries the `kind`) and the slot `Formats`,
  public so that a client command can reach it with `other_state`
  (`view.format` runs in a command context with no `Session`).
  `Formats::of(&Document)` makes the plan once per path and revision;
  `Session::format()` is the same for the current document, used by
  `follow` after a reload. `doc.close` drops the entry. `pathlamp-core`
  and `pathlamp-tui` now depend on `pathlamp-data` (the contract table
  already allows it).
* `crates/pathlamp-tui/src/format.rs`: the command and `FormatInfo`
  (also `view.info.format`). `DocView` has `format_asked` and
  `format_invalid`; `options.format` holds the plan while it is shown.
  `view.info` and the 1002 test use `Kind::of` only, so neither
  validates the text; only turning formatting on does, on the main loop.
  Large files are format-large-job's.
* `follow` (`view.rs`): another document resets the choice; a new
  revision keeps it and asks `Session::format()` again.
* The status word `formatted` comes after `follow`, before the mouse
  state, so it goes after the mouse word on a narrow line.
* After a switch the view keeps the cursor's row (by source offset) at
  the top when the cursor is on the line the top row shows, since the
  top of a one-line file is not a place to keep.
* The five `format.*` options are registered with "Not yet in effect."
  (all but their own story's), in `pathlamp-config`.
* A message line with the "not formatted" text clears when the next
  `view.format` succeeds; the message is our own words and two numbers.
* Docs: user guide section "Formatted JSON" (XML is said not to be
  formatted yet, as it is not), `docs/configuration.md` "Formatted data",
  `docs/commands.md` generated.
* The only list of shipped commands that needed the new name was
  `crates/pathlamp/tests/run.rs`; the others the brief names did not
  list any `view.*` command.
