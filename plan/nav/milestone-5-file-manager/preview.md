# Preview of the entry under the cursor

As a reader
I want to see the start of the file under my cursor without opening
it
so that I can scan a directory the way Midnight Commander's preview
pane lets me, without losing my place in the listing.

## Refinement

* New command `dir.preview {}`, in the `dir` namespace, operating on
  the open `directory` document: model data for a client to draw, not
  rendered output — the parsed first screen of the entry under the
  cursor, per the milestone's design note.
* "First screen" means a bounded number of blocks are parsed, not the
  whole file — enough for a client to draw an initial view, cheaply,
  even for a very large file. The full document is only fully parsed
  if the entry is actually opened (`nav.follow`, `dir.enter`).
* Because parsing can exceed a frame, `dir.preview` returns a job at
  once (`{"job": "j..", "state": "running"}`, per
  `docs/command-api.md`'s Jobs section), with the parsed preview
  delivered by a `dir.preview_finished` event, following the
  past-tense event-naming convention already used for
  `search.finished`.
* Debounced: moving the cursor rapidly must not queue a preview job
  per keystroke; only the entry the cursor rests on after a short
  pause is parsed. The pause length is a config option, not a
  hard-coded value — no research source gives one.
* An entry classified as binary (`fs.classify`, milestone 3) produces
  a preview result reporting its classification instead of parsed
  blocks, reusing the shape `target-kinds` (milestone 2) already
  established for binary link targets, rather than inventing a second
  format for the same situation.
* Out of scope: rendering the preview on screen — a client concern.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * Jobs: `crates/codeless-core/src/jobs/mod.rs`. `Jobs::spawn(command,
    work)` returns `{job, state: "running"}` at once; the worker has
    `is_cancelled()`; `Jobs::cancel(number)` marks a job `cancelled`
    and publishes its finished events itself. A handler that needs the
    session and the jobs uses `register_with_context` with
    `Context<'_, Open>` and `other_state::<Jobs>()`, cancelling the job
    it replaces, as `commands/sym.rs::start_index` and
    `commands/doc.rs::start_detection` do. `Session::wait_job` and
    `--wait` on `codeless run` and `codeless ctl` exist.
  * The entry under the cursor: `commands/dir.rs::current_directory(open)`
    and `codeless_nav::rows(&view.visible())` at the location's line,
    exactly as `dir.enter` finds it, with its errors 1001
    `dir.no_directory` and `dir.no_entry`.
  * Classification: `codeless_fs::classify` (extension first, then a
    NUL in the first 8 KiB), `codeless_fs::is_image` and
    `image_size_of`, composed in `commands/nav.rs::readable_file`. The
    binary shape target-kinds established is the data of error 1003
    `fs.binary_file` (`nav.rs::refuse_binary`): `{path, text: false,
    document_kind: "binary"}`, the fields of `fs.classify`.
  * Parsing by kind: `commands/doc.rs::parse_text(path, text,
    threshold)` (table, markdown, SGR, source, text; private today).
    `read_as_declared` reads a whole file with its `.editorconfig`
    charset and tab width; the preview reads a prefix instead.
  * The test double: `Session::hold_highlighting` and
    `hold_implicit_links`, a hook a worker calls once on its own thread
    before it works (`links.rs::Links::hold`); the jobs tests gate
    workers on a `Condvar` and never sleep
    (`crates/codeless-core/tests/jobs.rs`, `set_job_waker`).
  * Options: `crates/codeless-config/src/lib.rs::Options::builtin`
    (`options.register(name, default, help)`); a handler reads one
    through `ConfigLoad` (`doc.rs::long_line_threshold`,
    `config_files.rs::implicit_links`). `codeless_fs::DEBOUNCE` is
    100 ms, the reload debounce.
* **What the story got wrong or left open.**
  * There is no `dir.preview_finished`. The framework publishes
    `job.finished` and then `<namespace>.finished` for every job, the
    namespace being the command's: `doc.implicit_links` ends with
    `doc.finished`, `search.tree` with `search.finished`. `dir.preview`
    ends with **`dir.finished`**, whose `Status` carries `command:
    "dir.preview"`, `state`, and the preview as `result`. The criteria
    are corrected below.
  * The debounce. The core has no timers except the key timeout the
    loop arms and the jobs' threads, and the delay must not be in the
    main loop. It lives in the worker: a cancellable wait of
    `dir.preview_delay` milliseconds (`thread::park_timeout` in slices,
    or a `Condvar`, checking `is_cancelled`), then read and parse. A
    new `dir.preview` cancels the previous job of the same directory
    document before spawning (a `Previews` slot: path → job number, as
    `links.rs::Links::running`), so a client calls `dir.preview` on
    every cursor move and only the entry the cursor rests on is parsed
    (milestone question 5). In tests the hook `Session::hold_preview`
    stands in for the wait: the worker calls it where it would wait,
    then checks cancellation. So a test calls `dir.preview` twice,
    opens the gate, and sees the first job end `cancelled` and the
    second `done`: one parse, no clock.
  * The result, model data for a client (question 6), discriminated by
    `kind` as `nav.follow`'s is (P14), always with the entry's `path`:
    `document` with `document` (a `Document` as `dir.open` returns one,
    of the file's kind, holding the first `dir.preview_blocks` blocks
    over the prefix read) and `truncated` (the file had more);
    `directory` with `document` (a directory document of the first
    `dir.preview_blocks` entries, `codeless_nav::tree_document`) and
    `truncated`; `image` with `width` and `height` when the header
    gives them; `binary` with `text: false` and `document_kind:
    "binary"`. A client sanitises when it draws, as for every document
    it fetches.
  * "First screen": the worker reads at most `PREVIEW_BYTES` (a
    constant, 64 KiB), cut back to the last line ending, decodes it as
    `read_as_declared` does, parses it with `parse_text` and keeps the
    first `dir.preview_blocks` blocks. The markdown and source parsers
    take whole texts; 64 KiB parses well under a frame, and the file's
    size does not matter.
  * Two options, read when `dir.preview` is called: `dir.preview_delay`
    (milliseconds, default 100, as the reload debounce) and
    `dir.preview_blocks` (default 64, at least 1). No option for the
    byte cap.
  * `doc.close` of the directory document cancels its preview job, as
    it cancels detection (`doc.rs::cancel_detection`). No `when_done`
    hook: the session keeps nothing of a preview; the client reads it
    from `dir.finished` or `--wait`.
  * The command is registered from a module of its own,
    `commands/preview.rs` (as `search_tree.rs` is), so that
    sibling-step's `dir.rs` and this story do not meet.
  * Contracts: `dir.preview | — | a job` holds; the event is the
    framework's; nothing is extended. The crates are codeless-core and
    codeless-config, not codeless-nav or codeless-fs, which it only
    calls.
* **Files touched:** `crates/codeless-core/src/commands/preview.rs`
  (new), `commands/mod.rs` (the module and `NAMESPACES`),
  `commands/doc.rs` (`parse_text` and `read_as_declared` opened to the
  module; cancel on close), `src/session.rs` (`hold_preview`),
  `crates/codeless-config/src/lib.rs` (the two options),
  `docs/configuration.md` (a preview section), tests
  `crates/codeless-core/tests/preview.rs` and
  `crates/codeless/tests/preview.rs` (new).
* **Split roles:** none (a job in the jobs table, not the main loop; no
  sanitising or source mapping changes).
* **Points 5 → 6**: the deterministic test of the debounce, the
  cancellation of the job it replaces, and the four result kinds are
  more than the story counted.
* **Model:** opus (threads, cancellation, the ordering of the jobs
  framework).

## Acceptance criteria

Rewritten on 2026-10-18: the event is `dir.finished`, the result has a
`kind`, and the debounce test uses a gate, not a clock.

- [x] `dir.preview` with the cursor on a markdown entry returns `{job,
      state: "running"}` at once; `job.wait` on it, and the
      `dir.finished` event, give `command: "dir.preview"` and a
      `result` with `kind: "document"`, the entry's `path`, and a
      `document` of kind `markdown` whose blocks are the file's first
      blocks.
- [x] On a binary entry the result is `kind: "binary"`, `text: false`,
      `document_kind: "binary"` and no `document`; on a PNG entry
      `kind: "image"` with `width` and `height`; on a directory entry
      `kind: "directory"` with a directory document of its entries.
- [x] Two `dir.preview` calls for different entries, the workers held
      at their delay with `Session::hold_preview`: after the gate
      opens, the first job's `dir.finished` says `cancelled` and the
      second's `done` with the second entry's path; exactly one
      `dir.finished` has `state: "done"` (no sleeps: `set_job_waker`
      and the gate, as `tests/jobs.rs`).
- [x] With `dir.preview_blocks` set to 3, an entry of a thousand
      paragraphs previews as three blocks with `truncated: true`; an
      entry of two paragraphs has `truncated: false`; the option
      refuses 0.
- [x] A file larger than the byte cap previews within it: the
      `document`'s text ends at a line ending and is no longer than
      the cap.
- [x] `codeless ctl dir.preview --wait` (black box, over the socket,
      after `dir.open` of a throwaway directory) prints the preview of
      the entry under the cursor.
- [x] The current document is not a directory, or the cursor is on no
      entry: error 1001, and `job.list` shows no new job.

## As built (2026-10-27)

* `crates/codeless-core/src/commands/preview.rs` registers
  `dir.preview` and holds the `Previews` slot (directory document path
  → running job number, and the test hook). On the main thread the
  handler only finds the entry under the cursor (1001
  `dir.no_directory` / `dir.no_entry`, no job started), cancels the
  directory's running preview, and spawns the job. The worker waits
  `dir.preview_delay` in 5 ms slices, checking cancellation (or, with
  `Session::hold_preview` set, calls the hook in place of the wait and
  then checks), and then classifies and reads. The job ends with the
  framework's `dir.finished`.
* The result is discriminated by `kind`, always with `path` (the
  entry's path as listed, not canonicalised): `document` (`document`,
  `truncated`), `directory` (`document`, `truncated`; the listing in
  the open document's hidden, sort and reverse state), `image`
  (`width`, `height` when known), `binary` (`text: false`,
  `document_kind: "binary"`).
* Drift: `dir.rs::current_directory` is private and `dir.rs` was
  hands-off (sibling-step), so `preview.rs` finds the entry itself with
  the same `Open` calls and error kinds; it also has its own small
  `list_error`. `read_as_declared` stays private: `doc.rs` gains
  `read_prefix(path, cap)` (reads at most `cap` + 1 bytes, cuts back to
  the last `\n` when there was more, and says so), sharing a new
  `decode` with `read_as_declared`; `parse_text` is `pub(super)`. A
  prefix with no line ending in its first 64 KiB is kept at the cap.
* `truncated` is true when the file had more than the 64 KiB read or
  the parse had more than `dir.preview_blocks` blocks; for a directory,
  when it has more entries.
* Options `dir.preview_delay` (u64 ms, default 100) and
  `dir.preview_blocks` (non-zero, default 64) in `codeless-config`,
  read through `ConfigLoad`; documented in `docs/configuration.md`
  ("Previews"). `doc.close` cancels the directory's preview.
* Tests: `crates/codeless-core/tests/preview.rs` (the four kinds, 1001
  twice, the gated debounce, close, blocks option, byte cap) and
  `crates/codeless/tests/preview.rs` (`ctl dir.preview --wait` over a
  headless server). `dir.preview` added to the sorted command lists in
  `tests/commands.rs`, `tests/discover.rs` and `codeless/tests/run.rs`.

## Execution notes

* **Crates:** codeless-core (the command, the `Previews` slot, the
  test hook), codeless-config (the options).
* **Commands:** dir.preview; the event `dir.finished` (the framework's).
* **Depends on:** directory-document, cursor-memory, classify
  (nav/milestone-3); core 2 (jobs).
* **Model:** opus.
