# A `tags` file and the ignore files cost what they are worth

As a reader of a repository I have just cloned
I want its `tags` file and its ignore files to be answered from or left out in a bounded time, and never silently
so that nothing in a project can hold pathlamp, take its memory or turn off the ignore rules unseen.

## Refinement

* **Found 2026-12-27** by the independent review of project-files-looked-at-first and editorconfig-in-bounded-time, each
  confirmed by running. **Security.** 0.2.0 has 1 to 4; 5 came with project-files-looked-at-first; 6 is the check.

  1. **A `tags` file with a very long line stops the main loop.** A line that is too long to be one is read to its end, in
     the header and at each step of the search by halves; a sparse file of 200 GB costs a clone or an archive nothing.
     **Settled:** each open and each look-up reads at most 8 MiB (`UNSORTED_LIMIT`), whether the file is sorted or not;
     when that is spent there is no answer, and the message for files left out names the file.
  2. **A tag that names a large file aborts pathlamp**, which reads the file whole to find the name on its line.
     **Settled:** at most `DEFAULT_MAX_FILE_SIZE` (8 MiB), as the symbol index has; a larger one is left out with the
     message. An open document answers from its own text, whatever its size.
  3. **Ignore files within the limits of size cost too much.** One file of 128 KiB with lines `*N[U+0080-U+10FFFF]*`
     beside a hundred files with ordinary names makes the library ask for tables of 21 GB: pathlamp aborts where the
     system does not give it, and took 41 GB of memory in a minute where it did. With other names it costs 15 ms for each;
     eight nested ones held `search.tree` for 12 to 29 s.
     **Settled:** the limits on rules with wildcards below, and `ignored_ancestor` runs in the job of `search.tree`, not
     before it on the main loop.
  4. **All rules of an ignore file can be dropped silently:** one that is too much for the library as one set has none
     (`secret.md` and then 12,000 lines `*xN*`). **Settled:** the rules are held in several sets, so that those that
     can hold do; what does not is said with the message.
  5. **An ignore file or an `.editorconfig` that is there and cannot be read** (no permission; leased by another program for longer than pathlamp
     waits) counted as absent without a word. **Settled:** it is named as left out, with the reason. One that does not
     exist is silent.
  6. **The check `opened-files` misses** `use` lists over several lines, `pub(crate) use`, renamed imports,
     `OpenOptions::default()`, `fs::copy`, `File::open_buffered`, and the helper called with `u64::MAX`.

* **The limits on ignore rules**, a rule with a wildcard being one with `*`, `?`, `[` or `{` that is not escaped:
  * **2,000 rules with wildcards for each file, and 4,000 in force at one place of a walk** (the files of the directory
    and of those above it). Files beside each other do not add up: a repository can have hundreds of small ones.
  * The first ones hold, in the order in which they are read. A plain rule always holds, wherever it stands in the file.
    A file that has a rule left out is named with the message.
  * Measured with `ignore` 0.4.33 in a release build, on a busy machine. Ordinary: 5,000 plain lines compile in 7 ms and
    cost 0.1 µs for each name, 14,217 plain lines (128 KiB) 17 ms and 0.2 µs. Ordinary rules with wildcards, as one
    set: 100 cost 0.4 µs a name, 300 9 µs, 1,000 0.1 ms, 3,000 0.4 ms.
  * Hostile, as one set: 1,000 of the lines above cost 3.7 ms a name, 4,000 13 ms, all 8,260 of a file 15 ms.
    **In sets of at most 100 rules and 8 KiB of text** 4,000 cost at most 0.7 ms a name, and the worst of six other
    kinds of line 1.9 ms (5.5 ms for `*N*.rs` with names that end in `.rs`). A debug build takes about ten times as
    long. Without the limit, eight files at 128 KiB in such sets cost 16 ms a name: sets alone are not enough.
* **Settled after the tests, 2026-12-27:**
  * **The budget is 8 MiB of bytes read**, not 4 MiB: an unsorted `tags` file of up to 8 MiB is read whole at each look-up
    and goes on to answer, one of exactly 8 MiB too. The search by halves reads a block of 64 KiB twice for each step:
    3.0 MB for an ordinary file of 300 MB, 3.5 MB for one of 2 GB. An unsorted file above 8 MiB has never had an answer;
    now the message says so.
  * **The source files that one look-up reads for its tags are at most 32 MiB together.** What is above is not read, and each
    such file is said to be left out. 200 sparse files of 8 MiB, which a clone holds in some kilobytes, took 1.6 GB and
    13 s on the main loop in a debug build.
  * **An `.editorconfig` that may not be read, or whose lease is kept, is named** as the ignore files are.
  * **`hash_of_file`** in `crates/pathlamp-fs/src/watch.rs`, the other place that reads without a limit, hashes by blocks and
    holds no whole file; no call with `u64::MAX` is left. That it takes little memory has no test: it would need a
    program that watches a file while this grows. A guard has the hash be that of the bytes, in files of about a block.
  * `fs.list` with `ignore=true` reads the rules on the main loop: a story of its own, list-rules-beside-the-loop.
* **Settled after the second review, 2026-12-27:**
  * **A name very many times on one line.** For each place of a name the column was counted from the start of the line: 8 MiB of
    `helper ` on one line, named by a tag, held the main loop for minutes. The time grows with the length of the line only.
    What is beside it was looked at: `sym.definition`, `sym.search` and `sym.references` check at most 200 candidates, and the
    symbols of a file come from lines of at most 20,000 bytes, so these are bounded (200 references on such lines give a list of 7.6 MB
    in 2 s in a debug build). **`sym.callers` was not:** the function around each call was looked for among all the symbols of the
    file, which grows with the square of them: some 15 s for 33,600 calls in 300 KB in a debug build on a
    busy machine, on the main loop. It is mended here too.
  * **Small ignore files are bounded together.** Every star after the first of a rule is costly to the crate, and the costly
    rules are counted over all files in force at a place. What is above goes to pathlamp's own matcher, so nothing is left out
    that was not before. In a debug build on a busy machine, the walk of the first test took more than 45 s with the
    crate and 6 s when our own matcher had all the rules, one after the other; the times are for that comparison only.
  * **A form of `globset` that our own matcher does not know** is no longer taken for its bytes: the rule goes to the crate if
    it is cheap, and otherwise is left out with the message.
  * **A `tags` file that may not be read** is named with the reason.
* A guard of project-files-looked-at-first said that none of 65,536 rules `*` holds. It is changed: they leave everything
  out, with the message.
* **For a patch release from v0.2.0:** 1, 2 and the job of 3 are in code that 0.2.0 has nearly as it is
  (`pathlamp-index/src/tags.rs`, `providers/mod.rs`, `search_tree.rs`). 3, 4 and 5 are in `rules.rs`, `ignored.rs` and
  `left_out.rs` of pathlamp-fs: `rules.rs` and `left_out.rs` come with project-files-looked-at-first, which has to be
  taken first; 0.2.0 has the walk's rules in the `ignore` crate. 6 is for `main` alone.

## Acceptance criteria

- [x] `sym.definition` answers in little time and memory when `tags` is sparse and huge, with the hole in the header, after
      it, in the middle of the sorted lines, or with no line ending at all; the message names the file once. A sorted file
      of hundreds of MB, one with some lines that are too long, and an unsorted one of up to 8 MiB answer as before.
- [x] An unsorted `tags` file above 8 MiB gives no answer and one message.
- [x] The files that one look-up reads for its tags are at most 32 MiB together, and those left out are named.
- [x] A tag that names a file above 8 MiB gives no candidate and one message; one of exactly 8 MiB, and an open document of
      any size, are candidates.
- [x] `search.tree`, `search.files` and `fs.list` below eight nested ignore files full of rules with wildcards answer in
      little time and memory, with a message. Thousands of plain rules, and 2,000 with wildcards, hold as before without
      one.
- [x] A name a million times on one line, and a hundred thousand calls of one name, are answered in seconds in a debug
      build; the columns are the same as before, also after characters that are not ASCII.
- [x] Few rules with many stars in each of hundreds of directories, or in one file, do not hold a walk, and all of them hold
      without a message.
- [x] `search.tree` returns its handle before any ignore file is read; `also` in the job's result is as before.
- [x] A plain rule holds whatever the other lines of its file are; which rule wins does not depend on the sets; no rule is
      left out without the message.
- [x] An ignore file or an `.editorconfig` that may not be read, or whose lease is kept, and a `tags` file that may not be
      read, are named with the reason; one that does not exist, and a directory that cannot be looked into, are silent.
- [x] The check `opened-files` finds each of the forms above, and the workspace passes it.

## Execution notes

* **Crates:** pathlamp-index, pathlamp-core, pathlamp-fs, xtask. **Split roles** (P100). After editorconfig-in-bounded-time.
* The documentation to change: "A project's settings files that are left out" and "Tags files" in `docs/configuration.md`.
* **Points:** 5. **Model:** opus.

**Verified 2026-12-27** by the orchestrating session: 15 red commits proven. Two opus reviews; the second look said merge, after
4.6 million random calls and 12,600 random trees with the same answers as before. Full `ci` at b3466784: 12,302 tests passed, none
failed. The run before it had 4 timeouts in 3 programs while the machine was short of memory; these passed 12 of 12 alone, and the
pipe tests 748 of 748 under load. Known and left: a tag with only a pattern is looked for in files up to 2 MiB, also when the
document is open; what follows a line that is not UTF-8 is still silent (ignore-line-not-utf8); tags-that-name-one-place. Not tried:
Windows, macOS.
