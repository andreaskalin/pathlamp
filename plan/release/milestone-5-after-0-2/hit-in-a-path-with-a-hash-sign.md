# A hit opens its file, whatever the file is called

As a reader whose project is in `~/src/c#/`, or who has downloaded `My%20notes.md`
I want enter on a hit to go there
so that a list of results is of use.

## Refinement

* **Found 2026-12-30** by a review by reading, and **tried** in a release build: `search.filter_lines` in `c#/a.txt` and in `a%20b.txt`, enter on the hit: "the target … does not exist". If a file with the shortened name exists, that one is opened. Older than 0.2.
* **The cause:** the lists write the path into the link's target, and `resolve_for` in `crates/pathlamp-fs/src/lib.rs` first decodes `%XX` and then cuts at the first `#`. `nav.goto` (next and previous result) takes the path as it is and works.
* All lists for `#`: `commands/search.rs`, `search_tree.rs`, `sym.rs`, `git_status.rs`, `changes.rs`. For `%` and a name that ends in `:8080` only `search.rs` and `changes.rs`, which do not write `%25` and give `:LINE` without a column.
* **Settled:** as in a URL, the fragment is cut from the target as written, and only then are the parts decoded. So a markdown link to `c%23/a.md` works too. The lists write `%25` and `%23` and always `:LINE:COL`, through one function.
* **On the command line** `pathlamp 'c#/a.txt:3'` (`suffix` in `crates/pathlamp/src/opening.rs`) has the same fault: an argument that is an existing file, whole or without its `:LINE`, is that file.

* **Added by the review 2026-12-30** (seen in a release build): in a project with a directory called `https:` a plain `x.md` in the text, found by its name's end, was followed as a web address. A target written for a file is never one: a relative path with a `:` in its first part gets `./`.
* **A script sees** the targets of a list with `%` and `#` encoded and mostly with `:LINE:COL`; `docs/command-signatures.md` says so (`doc.links`). `%23` and `%3A` in a markdown link are characters of the name.

## Acceptance criteria

- [x] Enter on a hit opens the file at the hit's line in every list, for files and directories called `c#`, `a%20b.txt`, `a%23b`, `app:8080`, `#L3`; beside each lies a file with the shortened name, and it is not opened.
- [x] Property: for a random path and line, what the lists' function writes is resolved to the same path and line.
- [x] A markdown link with `%23` in the path and `#heading` after it goes to the heading; links as they are written today go where they went.
- [x] The command line opens such files, with and without `:LINE`.

## Execution notes

* **Crates:** pathlamp-fs, pathlamp-core, pathlamp. One implementer, test-first, and a fresh reviewer.
* **Points:** 3. **Model:** sonnet.
* **Verified 2026-12-30:** full `ci` at 6a03298d8 for four stories together, 14,833 passed, 0 failed; seven red commits proven, ed0240af2 to 2d0d91f9c. Its review found five points; four are mended, and that `%23` and `%3A` are characters of the name is meant. Not tried on Windows.
