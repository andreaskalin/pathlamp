# Directory listing

As a reader
I want to list a directory's contents with kind, size and modified
time
so that I can see what is there before I decide where to go.

## Refinement

* This story adds the directory part of `codeless-fs` (the crate
  exists from nav 2's `resolve`). The `ignore` crate and, if used, a
  natural-sort crate are new dependencies: `THIRD-PARTY.md` and
  `cargo deny check`.
* `fs.list { path, hidden: bool = false, ignore: bool = false, sort?
  }` returns `{ entries: [Entry] }`. `fs.stat { path }` returns one
  `Entry` for a single path, same shape.
* `Entry { name, path, kind: file | dir | symlink | other, size:
  Option<u64>, mtime: Option<i64>, error: Option<{code,
  message}> }`.
* Sorting: directories first, then natural order (numeric-aware, so
  `file2` sorts before `file10`), case-insensitive. `sort` selects an
  alternative key (name, size, mtime, kind, the same set as
  `dir.sort`); the default is name. `mtime` is seconds since the Unix
  epoch (JSON-friendly and sortable); `size` and `mtime` are absent
  for directories and entries that failed.
* Hidden entries (dotfiles) are excluded unless `hidden = true`. This
  is a toggle, not a hard rule, unlike markless, which hides
  dotfiles unconditionally (`docs/research/markless.md`, section 4).
* `.gitignore` rules, via the `ignore` crate already in the approved
  stack (`docs/architecture.md`'s Stack table, Search row), are
  applied only when `ignore = true`. Off by default here, matching
  the milestone's design note that ignore rules are off by default in
  the directory view.
* A listing failure for one entry (permission denied, a broken
  symbolic link) becomes an `Entry` with `error` set; it never fails
  the whole `fs.list` call.

## Acceptance criteria

- [ ] `fs.list path=.` returns entries sorted directories first, then
      case-insensitive natural order.
- [ ] Entries include `kind`, and `size` and `mtime` for regular
      files.
- [ ] A dotfile is excluded from `fs.list path=.` by default and
      included with `hidden=true`.
- [ ] A file matched by `.gitignore` is included by default
      (`ignore=false`) and excluded with `ignore=true`.
- [ ] An entry whose metadata cannot be read (a broken symbolic link)
      appears in the result with `error` set, and `fs.list` still
      returns successfully. A subdirectory without read permission
      is listed as an ordinary entry.
- [ ] `fs.list` of a path that does not exist is error 1001, and of
      a directory it may not read is error 1003: the per-entry rule
      does not apply to the listed directory itself.
- [ ] `fs.stat path=…` on a single entry returns the same shape as
      the matching element of `fs.list`.

## Execution notes

* **Crates:** codeless-fs, codeless-core.
* **Commands:** fs.list, fs.stat.
* **Depends on:** resolve (nav 2; creates `codeless-fs`).
* **Model:** sonnet.
