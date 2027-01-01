# An ignore file means to pathlamp what it means to git

As a reader of a project
I want the files that git ignores left out, and no others
so that a search finds what is the project's and hides nothing of it.

## Refinement

* **Found 2026-12-27** by the second review of tags-and-ignores-in-bounds, with random ignore files against `git check-ignore`:
  about 1 to 5 % of them differ. Older: the `ignore` crate reads them so, and pathlamp's own matcher was made to agree
  with it.
* **pathlamp shows what git ignores** for a `{` in a name or a rule, `[\]]`, `***/x`, some classes with `!`, and a `?` or a class
  that meets a letter that is not ASCII (git goes by bytes or characters otherwise than the crate).
* **pathlamp hides what git shows** for `{a,b}`, which are plain characters to git, `[!a/]` and `**//`. This is the worse half.
* **To settle:** pathlamp's own matcher reads all rules by git's syntax and the crate is no longer asked, or the crate is
  given a rule only when both mean the same by it. `.ignore` files are for other tools, which may expect the crate's meaning.

## Acceptance criteria

- [x] For random ignore files and names, `search.files` finds what `git check-ignore` does not name (a property test that
      runs where git is, with the forms above among its parts).
- [x] The differences that stay, if any, are listed in `docs/configuration.md` with the reason.
- [x] The time and memory of tags-and-ignores-in-bounds hold.

## Execution notes

* **Crates:** pathlamp-fs. **Split roles** (P100). After tags-and-ignores-in-bounds; ignore-line-not-utf8 is beside it.
* **Points:** 3. **Model:** opus.

## As built (2026-12-31)

* The matching of rules is our own (`crates/pathlamp-fs/src/rules`), after git's; the `ignore` crate stays for the types of files and as the oracle of a test.
* The property test compares with `git check-ignore`. Forms with `**` straight after plain characters are compared only from git 2.52 on, which mended a fault of its own there.
* What still differs is in `docs/configuration.md`: `core.ignoreCase` is not followed, a `.gitignore` that is a symbolic link is read, and composed names on macOS.
* A path is made ready once for all ignore files: 1,978 nested directories took some 100 s, and take 6.
* `red` proven for 1d9041c8e.
* **Verified:** a fresh review compared the matcher with git's own code in 103.7 million cases without a difference; its findings are mended.
