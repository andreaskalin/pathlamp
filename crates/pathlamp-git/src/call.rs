//! The argument list of each git call, as data.

/// One git call: the arguments after `git` and the options every call
/// gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCall {
    pub args: Vec<String>,
}

/// The call that says which repository git finds from the directory it
/// runs in ([`parse_repository`]). It runs nothing.
pub fn repository_call() -> GitCall {
    let args = [
        "rev-parse",
        "--absolute-git-dir",
        "--is-inside-work-tree",
        "--show-prefix",
    ];
    GitCall {
        args: args.into_iter().map(str::to_owned).collect(),
    }
}

/// What [`repository_call`] says.
#[derive(Debug, PartialEq, Eq)]
pub struct Found<'a> {
    /// The absolute path of the repository's own directory, any bytes.
    pub git_dir: &'a [u8],
    /// Whether the call's directory is in the work tree: not in a bare
    /// repository, nor when the repository names a work tree elsewhere.
    pub in_work_tree: bool,
    /// Whether the call's directory is below the top of the work tree.
    pub below_top: bool,
}

/// The output of [`repository_call`]; `None` when it is not that.
pub fn parse_repository(output: &[u8]) -> Option<Found<'_>> {
    // From the end: the path may have a newline in it.
    let mut lines = output
        .strip_suffix(b"\n")?
        .rsplitn(3, |byte| *byte == b'\n');
    let prefix = lines.next()?;
    let in_work_tree = match lines.next()? {
        b"true" => true,
        b"false" => false,
        _ => return None,
    };
    Some(Found {
        git_dir: lines.next()?,
        in_work_tree,
        below_top: !prefix.is_empty(),
    })
}

/// The call that lists what is configured, with where each setting is
/// from ([`parse_settings`](crate::settings::parse_settings)). It runs
/// nothing.
pub fn settings_call() -> GitCall {
    let args = ["config", "--list", "-z", "--show-scope", "--includes"];
    GitCall {
        args: args.into_iter().map(str::to_owned).collect(),
    }
}

/// The call that shows the commit, or any object, `id`.
///
/// `--format=raw` keeps the parents in the header; the `--no-*`
/// options switch off what the reader's configuration could make git
/// run or print instead; `--end-of-options` keeps an id from being read
/// as an option.
pub fn show_call(id: &str) -> GitCall {
    let args = [
        "show",
        "--format=raw",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-show-signature",
        "--end-of-options",
        id,
    ];
    GitCall {
        args: args.into_iter().map(str::to_owned).collect(),
    }
}

/// The call that lists the changed files of the whole work tree, with
/// the branch header that says whether `HEAD` exists. Without ahead and
/// behind counts: they are not shown, and git walks history to make them.
/// A submodule is listed when it is at another commit, not for changes
/// inside it: git starts itself there to find them, and that git goes by
/// the submodule's own configuration.
pub fn status_call() -> GitCall {
    let args = [
        "status",
        "--porcelain=v1",
        "-z",
        "--branch",
        "--no-ahead-behind",
        "--untracked-files=all",
        "--ignore-submodules=dirty",
    ];
    GitCall {
        args: args.into_iter().map(str::to_owned).collect(),
    }
}

/// The call that says where the directory it runs in is in the work
/// tree of the repository ([`parse_prefix`]). It runs nothing.
pub fn prefix_call() -> GitCall {
    let args = ["rev-parse", "--is-inside-work-tree", "--show-prefix"];
    GitCall {
        args: args.into_iter().map(str::to_owned).collect(),
    }
}

/// The output of [`prefix_call`]: the path of the directory from the top
/// of the work tree, ending in `/`, any bytes, empty at the top. `None`
/// for a directory that is not in the work tree.
pub fn parse_prefix(output: &[u8]) -> Option<&[u8]> {
    output.strip_prefix(b"true\n")?.strip_suffix(b"\n")
}

/// The call that diffs `HEAD` against the work tree for `path`, and for
/// a renamed file also `old_path`, so that git finds the rename.
///
/// The `--no-*` options switch off what the reader's configuration
/// could make git run or print instead; `-M` finds a rename, which git
/// does only when both paths are given; the paths come after `--`, the
/// old one first. Changes inside a submodule are not looked for, as in
/// [`status_call`]: a path covers a submodule at or below it, and git
/// would start itself there, by a configuration nobody has asked about.
pub fn diff_call(path: &str, old_path: Option<&str>) -> GitCall {
    let mut args: Vec<String> = [
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=dirty",
        "-M",
        // The files by name, before the patch (`diff::patch_without`).
        "--patch-with-raw",
        "-z",
        "HEAD",
        "--",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    args.extend(old_path.map(str::to_owned));
    args.push(path.to_owned());
    GitCall { args }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_git_says_of_the_repository_is_read_from_the_end() {
        for (output, git_dir, in_work_tree, below_top) in [
            ("/w/.git\ntrue\n\n", "/w/.git", true, false),
            ("/w/.git\ntrue\na/b/\n", "/w/.git", true, true),
            ("/w/.bare\nfalse\n\n", "/w/.bare", false, false),
            ("/a\nb/.git\ntrue\n\n", "/a\nb/.git", true, false),
        ] {
            let found = Found {
                git_dir: git_dir.as_bytes(),
                in_work_tree,
                below_top,
            };
            assert_eq!(parse_repository(output.as_bytes()), Some(found));
        }
        for output in ["", "\n", "/w/.git\n", "true\n\n", "/w/.git\ntrue\na\nb/\n"] {
            assert_eq!(parse_repository(output.as_bytes()), None, "{output:?}");
        }
    }
}
