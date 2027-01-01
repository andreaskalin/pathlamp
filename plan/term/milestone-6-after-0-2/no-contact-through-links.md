# Opening a document looks through no link to somebody's server

As a reader on Windows
I want a project's links to shares looked at only when I open them
so that opening a document reaches nobody's server.

## Refinement

* **Found 2026-12-25** with windows-no-uninvited-contact. A symbolic link or a junction in a project may lead to `\\evil\share`. Its text looks local, so the rule on the text (`paths::other_server_on`) does not see it.
* Hard to deliver: git on Windows writes a link as a text file unless `core.symlinks` is on; an unpacked archive may hold one.
* **Split 2026-12-31** after a design by reading (opus): it is some 11 points, not 3. The listing is not the worst: opening a document looks at `.git`, `.editorconfig`, the ignore files and at links on the way to the paths in its text. This story is that part, with the walker that the two others use: no-contact-through-links-in-lists, no-contact-through-links-in-git.

**The walker.** In pathlamp-platform, beside `beneath::Node` and `Disk.node`, which look at a part without following it:

```rust
pub enum Leads { Nowhere /* a part is not there */, Here, Away }
// links.rs, pure: `node` is the only thing that reads the disk
pub fn leads_on(os: Os, path: &Path, base: &Path, node: &mut dyn FnMut(&Path) -> io::Result<Node>) -> Leads;
// sight.rs: `Look` gets `node`, with `Disk.node` as its default
impl Sight { pub fn leads(&self, path: &Path, base: &Path) -> Leads }
```

* Off Windows: `Here`, without a look. Else the rule on the text first, then part by part from the top, for a look at a path follows links in its middle. Parts shared with `base` are not looked at: `base` is canonical and the reader's own.
* A link's text is judged by the rule on the text before anything behind it is touched. A relative link goes on from the link's real directory. More than 40 links, `..` above the top, `..` after a name in a link's text, a device, and a link that cannot be read are `Away`. `\\?\Volume{…}\` is a disk of this computer. A mapped drive letter is the reader's own (`docs/user-guide.md`).
* **What `Away` means to a caller:**
  * paths in a document (`resolve_for`): `unchecked: true`, as for a server in the text
  * `.git` in a directory above: that directory is the root still, and nothing in its `.git` is read
  * `SettingsFiles::read`: left out, with a refusal of its own, so that the reader is told
  * `tags` and the files that it names: no candidate; `Sight::canonical_under` asks before it canonicalizes, which covers its three callers
* **Accepted:** somebody who may write in the project can swap a link between the look and the opening, as for `user.open_with`.
* **Settled** (2026-12-31, as today unless Andreas says otherwise): one Enter on a link opens it; what git itself follows inside `.git` is a limit that `docs/configuration.md` states.

## Acceptance criteria

- [x] `leads_on` is right for a link to a share in each way of writing it, a device, a relative link, a chain, a loop, a link in the middle, a volume, a mapped drive and the server that `base` lies on; it asks for nothing behind a link that leads away (property test), and off Windows it makes no look.
- [x] Opening a document, and each new revision of it, looks through no such link at `.git`, `.editorconfig`, `.ignore`, `.gitignore`, `.git/info/exclude`, nor on the way to a path in its text; `doc.links check` says `unchecked`.
- [x] The same holds for `tags` and the files that it names.
- [x] Links and junctions that stay on this computer work as before, and a link that the reader follows opens as before.
- [x] The reader is told of a settings file that was left out for this.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-fs, pathlamp-core. **Split roles** (P129).
* **Tests:** the pure part has a double that fails the test when it is asked for anything behind a link that leads away. On Linux a link may hold the text `\\evil\share`, which is a valid local name there too: a real directory of that name beside the link shows whether the code followed it, with `Sight::new(Os::Windows, …)`. On Windows: `crates/pathlamp/tests/windows_no_contact.rs`, whose traps are named pipes of this computer.
* **Not on GitHub before the version with it is released.**
* **Points:** 5. **Model:** opus (security).

## Done (2027-01-01)

* Built for 0.2.4 first and carried over to `main`'s code. Reviewed twice there and three times here; each review found something, and all of it is mended but for the list below.
* **More than the three stories said:** git.blame, git.diff and the change marks of an open file that has become such a link; on `main` also the images of a document, the look for special files, and the stamp of a changed file.
* **Run on Windows 11** (Andreas's laptop, 2027-01-01, the code of 0.2.4): 0.2.3 fails as it should, with contact at nearly all of 62 places; the mend passes, 18 tests, 64 places shown and none contacted. git is found on `PATH`, and ordinary folders open as before. The code of `main` has not run there.
* **Not proven on Windows:**
  * That a junction to a server is refused. `mklink` makes none, so none was there before or after the mend. Junctions are read by the same code as symbolic links, and one that stays on the computer is followed as it should.
  * That git.diff had the fault before its mend: the harness gave pathlamp no `PATH`, so no git was found. It is proven on Linux (`links_away_git_open.rs`). The test gives a `PATH` since; that has not run on Windows.
* **Not proven red here:** the Windows cases (`windows_no_contact.rs`), which only run on Windows. The image tests need the feature `pictures`.
* **Left, for triage:** a directory or file that is swapped for such a link while it is open is still followed by what hands the file to another program (`open_with`, `editor.open`), and by git.status and `fs.root` when a directory above was swapped. Each needs somebody who may write in the folder at that moment.
