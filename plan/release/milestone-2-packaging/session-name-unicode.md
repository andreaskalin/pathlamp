# A session named after a folder keeps the folder's letters

As a reader whose project folders have names like `åtgärder` or
`データ`
I want the default session name to keep those letters
so that `session.list` and `codeless ctl --session NAME` show a name I
recognise, not `codeless` or `-------`.

## Refinement

* **Asked by Andreas, 2026-12-09** ("if it is possible, yes"), after
  session-names (ext 3) made the default name from the project
  folder with ASCII letters only: `åäö` gives `codeless`, `ab åäö`
  gives `ab----` (`codeless_rpc::default_name`,
  `crates/codeless-rpc/src/lib.rs`).
* **What stays out, and why:** the name is a file name and a word an
  agent reads in lists, so it keeps only Unicode letters and digits
  (`char::is_alphanumeric`), `.`, `_` and `-`. Control characters,
  bidi and other format characters, spaces, symbols and combining
  marks without a base become `-` as today; none of them is
  alphanumeric. Look-alike letters from other scripts are a known
  risk (a folder `codеless` with a Cyrillic `е`); a name is not a
  permission (session-names), so this is accepted, and the list shows
  each session's `root`, which tells two look-alike names apart.
* **Normalisation:** a folder name in decomposed form (macOS file
  systems give `a` + U+0308) would lose its mark. Composing it (NFC)
  needs `unicode-normalization` (MIT OR Apache-2.0; a new dependency,
  recorded in `THIRD-PARTY.md`, `cargo deny`) or keeping a combining
  mark that follows a kept letter. The story's plan chooses; the
  result is the same name for the same folder on every platform.
* **Length:** at most 32 characters as today, and the socket path's
  byte limit still holds: a name whose path is too long falls back as
  `bind_free` already does (the process id).
* `--session NAME` and `session.rename` already accept such names
  (any plain file name); unchanged.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] A project folder `åtgärder` gives the session name `åtgärder`;
      `データ 2` gives `データ-2`; `ab åäö` gives `ab-åäö`.
- [x] The same folder name in composed and decomposed form gives the
      same session name.
- [x] Property test (session-names' test, widened): for any folder
      name, the default name is accepted by `socket_path_in`, holds
      only alphanumeric characters, `.`, `_` and `-`, does not start
      with `.` or `-`, is 1 to 32 characters long, and making a
      default name of it again changes nothing.
- [x] A name containing a control, bidi or format character from the
      folder never appears: those characters become `-`.

## Execution notes

* **Crates:** codeless-rpc (`default_name`), maybe the workspace
  dependencies.
* **Docs:** the scripting guide's "Sessions" part, where it says which
  characters stay.
* **Depends on:** session-names (merged).

## As built

* `default_name` (`crates/codeless-rpc/src/lib.rs`) composes the folder
  name to NFC with `unicode-normalization` (MIT OR Apache-2.0, pure
  Rust; already in the build through `caseless`, so `Cargo.lock` gains
  only the edge to `codeless-rpc` and `THIRD-PARTY.md` already lists
  it). Then `char::is_alphanumeric`, `.`, `_`, `-` stay; the rest
  becomes `-`.
* A combining mark that no precomposed letter absorbs (`q` + U+0308)
  becomes `-`; the name is the same on every platform.
* The byte limit needed no change: `bind_free` already passes over a
  name whose path is too long (`names.rs`).
* Tests: `crates/codeless-rpc/tests/default_name.rs` (examples,
  composed against decomposed, control and format characters, and the
  widened property test plus two new properties). Red commit first.
