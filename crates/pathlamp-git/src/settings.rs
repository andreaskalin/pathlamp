//! What a repository's own configuration sets, and what is put in the
//! place of it for a call of pathlamp's.
//!
//! A repository may be somebody else's: a folder unpacked from an archive
//! brings its `.git/config`. Its settings can name programs, files to
//! read and directories to write to. So git is asked for them by name
//! first (`settings_call`), which runs
//! nothing, and every one that `is_kept` does not know to be harmless
//! is overridden ([`overrides`]). The list is of what is kept, not of
//! what is dangerous: a setting that a later git, or a program such as
//! Git LFS, takes a program's name from is overridden without being
//! known here.

/// One setting that git lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// Whether the reader set it (their own files, the system's, the
    /// environment); else the repository did.
    pub readers: bool,
    /// Its name as git writes it: the section and the last part in lower
    /// case, what is between them as it is, any bytes.
    pub key: Vec<u8>,
    /// `None` when it has a name only, which means true.
    pub value: Option<Vec<u8>>,
}

/// The settings in the output of `settings_call`;
/// `None` when it is not whole.
pub fn parse_settings(output: &[u8]) -> Option<Vec<Setting>> {
    let _ = output;
    None
}

/// The settings, each a name and a value in the order to give them, that
/// put the reader's own values, or none, in the place of what the
/// repository sets and `is_kept` does not keep.
///
/// `is_plain` says whether the value of a setting that names a file for
/// git to read leads to one that can be read: a pipe or a device has no
/// end.
pub fn overrides(
    settings: &[Setting],
    is_plain: impl Fn(&[u8]) -> bool,
) -> Vec<(Vec<u8>, Vec<u8>)> {
    let _ = (settings, is_plain);
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(readers: bool, key: &str, value: &str) -> Setting {
        Setting {
            readers,
            key: key.into(),
            value: Some(value.into()),
        }
    }

    fn projects(key: &str, value: &str) -> Setting {
        setting(false, key, value)
    }

    fn readers(key: &str, value: &str) -> Setting {
        setting(true, key, value)
    }

    /// The overrides as `name=value`, every file being plain.
    fn put(settings: &[Setting]) -> Vec<String> {
        overrides(settings, |_| true)
            .into_iter()
            .map(|(key, value)| {
                let text = |bytes| String::from_utf8(bytes).unwrap();
                format!("{}={}", text(key), text(value))
            })
            .collect()
    }

    #[test]
    fn the_scope_says_whose_a_setting_is() {
        let listed = b"system\0a.b\n1\0global\0a.b\n2\0local\0a.b\n3\0worktree\0a.b\n4\0\
                       command\0a.b\n5\0submodule\0a.b\n6\0";
        let whose: Vec<bool> = parse_settings(listed)
            .unwrap()
            .iter()
            .map(|setting| setting.readers)
            .collect();
        assert_eq!(whose, [true, true, false, false, true, false]);
    }

    #[test]
    fn a_name_may_have_any_bytes_and_a_value_lines() {
        let listed = b"local\0filter.a=\xff.clean\nx\ny\0local\0core.bare\0";
        let settings = parse_settings(listed).unwrap();
        assert_eq!(settings[0].key, b"filter.a=\xff.clean");
        assert_eq!(settings[0].value.as_deref(), Some(b"x\ny".as_slice()));
        assert_eq!(settings[1].key, b"core.bare");
        assert_eq!(settings[1].value, None);
    }

    #[test]
    fn output_that_is_not_whole_is_no_list() {
        assert_eq!(parse_settings(b""), Some(Vec::new()));
        for cut in [
            b"local\0a.b\n1".as_slice(),
            b"local\0".as_slice(),
            b"loc".as_slice(),
        ] {
            assert_eq!(parse_settings(cut), None, "{cut:?}");
        }
    }

    #[test]
    fn every_setting_that_names_a_program_is_emptied() {
        for key in [
            "filter.f.clean",
            "filter.f.smudge",
            "filter.f.process",
            "diff.external",
            "diff.f.command",
            "diff.f.textconv",
            "merge.f.driver",
            "core.pager",
            "pager.status",
            "core.editor",
            "sequence.editor",
            "core.sshcommand",
            "core.gitproxy",
            "core.askpass",
            "core.fsmonitor",
            "core.hookspath",
            "core.alternaterefscommand",
            "core.virtualfilesystem",
            "core.unsetenvvars",
            "credential.helper",
            "credential.https://a.b/c.helper",
            "gpg.program",
            "gpg.ssh.program",
            "gpg.ssh.defaultkeycommand",
            "remote.origin.uploadpack",
            "remote.a.url.receivepack",
            "remote.origin.vcs",
            "submodule.a.update",
            "uploadpack.packobjectshook",
            "gc.recentobjectshook",
            "interactive.difffilter",
            "trailer.a.command",
            "alias.status",
            "hook.a.command",
            "hook.a.event",
            "lfs.extension.a.clean",
            "lfs.storage",
            "protocol.ext.allow",
            "trace2.eventtarget",
            "a.setting.of.tomorrow",
        ] {
            let put = put(&[projects(key, "evil")]);
            assert_eq!(put.first(), Some(&format!("{key}=")), "{key}");
        }
    }

    /// Those that git refuses when they are empty are among them.
    #[test]
    fn what_a_repository_needs_to_be_read_rightly_is_kept() {
        for key in [
            "core.repositoryformatversion",
            "core.autocrlf",
            "core.eol",
            "core.ignorecase",
            "core.precomposeunicode",
            "core.filemode",
            "core.symlinks",
            "core.longpaths",
            "core.bigfilethreshold",
            "core.checkstat",
            "extensions.worktreeconfig",
            "include.path",
            "includeif.gitdir:/a.b/.path",
            "diff.renames",
            "diff.context",
            "diff.f.xfuncname",
            "diff.f.binary",
            "submodule.a.active",
            "submodule.a.url",
            "remote.origin.push",
            "remote.a.b.promisor",
            "branch.a.b.remote",
            "gpg.format",
            "push.default",
            "index.version",
            "user.name",
        ] {
            assert_eq!(put(&[projects(key, "x")]), Vec::<String>::new(), "{key}");
        }
    }

    #[test]
    fn a_driver_of_the_name_of_a_setting_is_a_driver() {
        assert_eq!(
            put(&[projects("diff.renames.command", "evil")]),
            ["diff.renames.command="]
        );
    }

    #[test]
    fn what_the_reader_sets_is_left_alone() {
        let own = [
            readers("filter.f.clean", "mine"),
            readers("core.pager", "less"),
        ];
        assert_eq!(put(&own), Vec::<String>::new());
    }

    #[test]
    fn the_readers_values_are_put_back_in_their_order_and_once() {
        let settings = [
            readers("credential.helper", "one"),
            readers("credential.helper", "two"),
            projects("credential.helper", "evil"),
            projects("credential.helper", "evil too"),
        ];
        assert_eq!(
            put(&settings),
            [
                "credential.helper=",
                "credential.helper=one",
                "credential.helper=two"
            ]
        );
    }

    #[test]
    fn a_filter_whose_process_was_emptied_is_not_required() {
        let of_the_project = [
            readers("filter.f.clean", "mine"),
            readers("filter.f.required", "true"),
            projects("filter.f.process", "evil"),
            projects("filter.f.required", "true"),
        ];
        let required = |put: Vec<String>| {
            put.into_iter()
                .rfind(|setting| setting.starts_with("filter.f.required="))
        };
        assert_eq!(
            required(put(&of_the_project)).as_deref(),
            Some("filter.f.required=false")
        );
        // The reader's own process runs, so it goes on to be required.
        let mut both = of_the_project.to_vec();
        both.push(readers("filter.f.process", "mine"));
        assert_eq!(
            required(put(&both)).as_deref(),
            Some("filter.f.required=true")
        );
    }

    #[test]
    fn a_file_to_read_is_kept_when_it_is_plain() {
        for (key, none) in [
            ("core.attributesfile", ""),
            ("core.excludesfile", ""),
            ("blame.ignorerevsfile", ""),
            ("mailmap.file", ""),
            // Git refuses an empty one, and takes this on every system.
            ("diff.orderfile", "/dev/null"),
        ] {
            let settings = [
                readers(key, "mine"),
                projects(key, "plain"),
                projects(key, "pipe"),
            ];
            assert_eq!(put(&settings), Vec::<String>::new(), "{key}");
            let put: Vec<Vec<u8>> = overrides(&settings, |value| value != b"pipe")
                .into_iter()
                .map(|(_, value)| value)
                .collect();
            assert_eq!(put, [none.as_bytes(), b"mine"], "{key}");
        }
    }
}
