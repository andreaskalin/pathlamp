//! The argument list of each git call, as data.

/// One git call: the arguments after `git` and the options every call
/// gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCall {
    pub args: Vec<String>,
}

/// The call that says which repository git finds from the directory it
/// runs in: the absolute path of the repository's own directory and,
/// after it, that of the call's directory in the work tree, which is
/// empty at its top ([`repository_at_top`]).
pub fn repository_call() -> GitCall {
    let args = ["rev-parse", "--absolute-git-dir", "--show-prefix"];
    GitCall {
        args: args.into_iter().map(str::to_owned).collect(),
    }
}

/// The repository's directory in the output of [`repository_call`], when
/// the call ran at the top of the work tree; `None` when git found the
/// repository of a directory above.
pub fn repository_at_top(output: &[u8]) -> Option<&[u8]> {
    let output = output.strip_suffix(b"\n")?;
    let path = output.strip_suffix(b"\n")?;
    (!path.is_empty()).then_some(path)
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
pub fn status_call() -> GitCall {
    let args = [
        "status",
        "--porcelain=v1",
        "-z",
        "--branch",
        "--no-ahead-behind",
        "--untracked-files=all",
    ];
    GitCall {
        args: args.into_iter().map(str::to_owned).collect(),
    }
}

/// The call that diffs `HEAD` against the work tree for `path`, and for
/// a renamed file also `old_path`, so that git finds the rename.
///
/// The `--no-*` options switch off what the reader's configuration
/// could make git run or print instead; `-M` finds a rename, which git
/// does only when both paths are given; the paths come after `--`, the
/// old one first.
pub fn diff_call(path: &str, old_path: Option<&str>) -> GitCall {
    let mut args: Vec<String> = [
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "-M",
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
