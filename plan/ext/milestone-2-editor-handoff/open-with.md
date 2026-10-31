# Open with another program

As a reader
I want files codeless cannot show, such as images and PDFs, opened in
the right external program automatically
so that "open" always does something sensible, even outside markdown
and source code.

## Refinement

* **Decided (ext 2 question 3, P82; Andreas agreed on 2026-10-31):
  a rule is keyed by the file's extension**, lower case, without the
  dot: `[open_with.pdf] run = "zathura"`, `[open_with.png] run =
  "feh"`. The `[open_with.<kind>]` wording and the `image` example
  below are from before the decision. A file with no rule goes to the
  platform's opener, which finds a program by the file's type itself
  (on Linux `xdg-open` uses the MIME database, which also reads a
  file's first bytes).
* Adds `user.open_with`. Config: `[open_with.<kind>]` rules mapping a
  file classification, already produced by `fs.classify`, to a `run`
  program and a `mode` (default `async`, so a GUI viewer does not hold
  codeless's terminal; a rule can set `mode = "foreground"` for a
  program that wants it, reusing the same modes ext/milestone-1
  already built rather than inventing a sixth).
* Reuses `fs.classify`'s existing classification rather than defining a
  second notion of file kind, calling it as a command through the
  dispatcher rather than depending on `codeless-fs` directly (composition
  across domains happens in `codeless-core`, `docs/architecture.md`,
  Crates: "Rules"); example rules: `[open_with.image] run =
  "xdg-open"`, `[open_with.pdf] run = "xdg-open"`. The opener differs
  by platform: `xdg-open` on Linux and the BSDs, `open` on macOS
  (`open -W` waits, for a `foreground` rule). The documentation's
  examples show both, so a reader on a Mac is not sent to a program
  that does not exist there.
* A file kind with no configured rule falls back to the platform's
  opener, mode `async`: `xdg-open` on Linux and the BSDs, `open` on
  macOS, and on Windows `cmd /c start "" FILE`, since `start` is a
  `cmd.exe` builtin, not a program, and codeless runs programs without
  a shell. The opener's name comes from
  `codeless-platform`, the only crate that may know the platform, and
  reaches the command through `codeless-core`, which already depends on
  it. So a reader on a Mac opens a PDF with no configuration written.
  A configured rule for the kind wins over the fallback. Only a file
  the classifier cannot place at all returns error 1003 ("not
  permitted": binary file), unchanged from what happens today when
  codeless is asked to view an unclassified binary. (P55.)
* The file path is passed as the program's single argument, not on
  stdin — there is no "document" to feed a binary file, so this command
  always declares `stdin = "none"`.
* This command is what the directory view's "open" action falls back
  to for a file codeless cannot show; wiring that fallback into the
  directory key handling belongs to the track that owns that view, not
  here.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * `fs.classify` (`crates/codeless-core/src/commands/fs.rs`,
    `crates/codeless-fs/src/classify.rs`) answers `markdown`,
    `source`, `table`, `text` or `binary`, by extension lists, else
    by a NUL byte in the first block. There is no `image` or `pdf`
    class (`is_image` in `crates/codeless-fs/src/image.rs` knows PNG,
    JPEG and GIF by their headers, for `nav.follow`, and nothing
    more). Rules are keyed by extension (question 3 of the
    milestone), and the classifier is not consulted; its errors are
    kept: 1001 `fs.not_found` for a file that does not exist, 1003
    `fs.unreadable` for one that cannot be read (a
    `std::fs::metadata` before anything starts).
  * The platform's opener: `codeless_platform::clipboard::Os` and
    `current_os()` already tell Unix, macOS and Windows apart for the
    clipboard; `spawn.rs` gains `opener() -> Vec<String>`
    (`["xdg-open"]`, `["open"]`, `["cmd", "/c", "start", ""]`),
    chosen by `cfg`, in the one crate that may know (hard rule). Core
    appends the path. `nav.external_command` (`crates/codeless-tui/src/external.rs`,
    the option's text in `crates/codeless-config/src/lib.rs`) shows
    the rule for appending: one argument, exactly as given.
  * Running: the composed-declaration entry point of
    `commands/user.rs` that open-in-editor adds: argv = the rule's
    `run` words plus the path, the rule's `mode` (`async` by default;
    `foreground` through the handoff), stdin none, stdout ignored.
    `async` returns the job handle at once (ext 1's `spawn::run`, the
    child in its own process group, reaped by the job); `foreground`
    holds the loop as ext 1 does.
  * The `[open_with]` table: a reserved table in
    `codeless_config::file` beside ext 1's `commands` and `hooks`
    (the `KEYS_TABLE` precedent, `crates/codeless-config/src/file.rs`),
    parsed by `crates/codeless-ext/src/open_with.rs` (new, pure):
    `[open_with.<ext>]` with `run` and `mode`, the mode parser of
    ext 1's `declare.rs`, an issue with its line for a bad mode or an
    empty `run`; read from every layer's text (`ConfigLoad::files`,
    user-commands), the later layer replacing by extension; replaced
    on `config.reload` as the user commands are.
  * The parameter: `path`, resolved as `nav.goto` resolves one
    (`commands/fs.rs::resolve_path`: against the current document's
    directory, `~`, the root).
  * The directory view: `dir.enter` refuses a binary entry with 1003
    `fs.binary_file` and an image with `fs.image`, the `path` in the
    error's data (`commands/dir.rs`). The tui's fallback to
    `user.open_with` on those errors is the tui track's, as the story
    says; what it needs is there.
* **What the story got wrong or left open.**
  * `[open_with.image]` and `[open_with.pdf]` keyed by a
    classification: no such classes; keyed by extension now
    (`[open_with.pdf]`, `[open_with.png]`), one table per extension.
  * "A file the classifier cannot place returns 1003": with
    extension keys there is no such file; a file with no rule goes to
    the opener (P55). The third criterion is the two filesystem
    errors now.
  * "Reuses `fs.classify` through the dispatcher": nothing to reuse;
    dropped.
  * "The test learns the opener's name from `codeless-platform`": it
    reads `spawn::opener()` and puts a stub of that name first on
    `PATH`; on this project's runners that is `xdg-open`.
  * `user.open_with` takes a parameter, so it cannot be a declared
    command (milestone, question 1): a Rust command of
    `codeless-core`.
* **Files touched:** `crates/codeless-ext/src/open_with.rs` (new),
  `lib.rs`, `crates/codeless-config/src/file.rs` (the reserved
  table), `crates/codeless-platform/src/spawn.rs` (`opener`),
  `crates/codeless-core/src/commands/open_with.rs` (new),
  `commands/mod.rs`, `commands/config.rs` (reload), tests under
  `crates/codeless-ext/`, `crates/codeless-core/tests/` and
  `crates/codeless/tests/`, `docs/configuration.md` (a section
  "Opening with another program": the table, the opener per
  platform, the examples for Linux and macOS).
* **Split roles:** none.
* **Points 3 → 4**: the reserved table, the opener and the reload are
  new to the story.
* **Model:** sonnet.

## Acceptance criteria

- [ ] With `[open_with.png] run = "my-viewer --fit"`, `codeless ctl
      user.open_with path=…` on a fixture `.png` runs the stub
      `my-viewer` with `--fit` and the file path as its last argument
      and nothing else (the stub captures argv); the extension is
      matched without regard to case.
- [ ] A fixture `.pdf` with no rule is opened with the platform's
      opener (`spawn::opener()`, a stub of that name first on `PATH`),
      with the file path as its only argument.
- [ ] A path that does not exist is error 1001 `fs.not_found`, one
      that cannot be read 1003 `fs.unreadable`; no program starts.
- [ ] `[open_with.pdf]` and `[open_with.png]` are independent:
      changing one rule's `run` does not change the other's
      invocation; a rule in the user file replaces one for the same
      extension in `base.toml`, and after the user file is changed
      and `config.reload` runs, the new `run` is used.
- [ ] A rule with `mode = "async"` returns a job handle before the
      stub exits (`job.status` `running` while it sleeps, `done`
      after); a rule with `mode = "foreground"` runs through ext 1's
      foreground path and the dispatch's `--wait` result reports the
      stub's exit status, under `serve --headless`, exercised through
      the dispatcher in both cases.
- [ ] A rule with `mode = "sideways"` is a configuration issue naming
      the file and the line; the other rules of the file hold.

## Execution notes

* **Crates:** codeless-ext, codeless-config (the reserved table),
  codeless-platform (the opener), codeless-core (the command).
* **Commands:** adds user.open_with.
* **Depends on:** ext/milestone-1 (user-commands, foreground-mode);
  open-in-editor's composed entry point (the first to merge adds it).
* **Model:** sonnet.
