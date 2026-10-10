//! The external URL policy: what the client does with the URL of a
//! link that `nav.follow` reports as `kind = "external"`.

use crate::status::clean;

/// The schemes the `command` policy starts a program for.
const RUN_SCHEMES: [&str; 3] = ["http", "https", "mailto"];

/// A URL that may be copied or handed to a program: only [`vet`] makes
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Usable<'a>(&'a str);

impl<'a> Usable<'a> {
    pub(crate) fn as_str(self) -> &'a str {
        self.0
    }
}

/// Decides what `url` may be used for. A URL is usable exactly when the
/// sanitising of the message line ([`clean`]) leaves it as it is: it
/// holds no control and no bidirectional-control character. Any other
/// is refused, and the error is the form to show: the URL as the
/// message line would draw it.
pub(crate) fn vet(url: &str) -> Result<Usable<'_>, String> {
    let shown = clean(url);
    if shown == url {
        Ok(Usable(url))
    } else {
        Err(shown)
    }
}

/// Whether the `command` policy runs a program for `url`: its scheme is
/// `http`, `https` or `mailto`, in any case.
pub(crate) fn runs(url: Usable<'_>) -> bool {
    url.as_str().split_once(':').is_some_and(|(scheme, _)| {
        RUN_SCHEMES
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known))
    })
}

/// The argument vector the `command` policy starts for `url`: the
/// words of `command` (split on whitespace, no quoting: no shell reads
/// it), then the URL as one argument, whatever it holds. `None` when
/// `command` names no program.
pub(crate) fn argv(command: &str, url: Usable<'_>) -> Option<Vec<String>> {
    let mut words = command.split_whitespace().peekable();
    words.peek()?;
    Some(
        words
            .chain(std::iter::once(url.as_str()))
            .map(str::to_owned)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn unsafe_char(c: char) -> bool {
        c.is_control()
            || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }

    fn usable(url: &str) -> Usable<'_> {
        vet(url).unwrap()
    }

    #[test]
    fn a_url_of_printable_characters_is_usable_as_it_is() {
        for url in [
            "https://example.org/page?q=1#top",
            "https://e.org/a b \"q\" 'r' $(touch pwned) `id`; x | y & z",
            "https://e.org/%s%n{}{0}",
            "https://e.org/\u{e5}\u{4e2d}\u{1f600}",
            "mailto:a@b.c?subject=-x --y",
        ] {
            assert_eq!(vet(url).map(Usable::as_str), Ok(url));
        }
    }

    #[test]
    fn a_url_with_a_control_or_bidi_character_is_refused_with_its_display_form() {
        assert_eq!(
            vet("https://evil.example/a\u{1b}]0;PWNED\u{7}b"),
            Err("https://evil.example/a\u{fffd}]0;PWNED\u{fffd}b".to_owned())
        );
        for c in [
            '\u{0}', '\t', '\n', '\r', '\u{1b}', '\u{7f}', '\u{85}', '\u{9b}', '\u{9c}', '\u{61c}',
            '\u{200e}', '\u{200f}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}',
        ] {
            let url = format!("https://e.org/a{c}b");
            assert_eq!(
                vet(&url),
                Err("https://e.org/a\u{fffd}b".to_owned()),
                "{c:?}"
            );
        }
    }

    proptest! {
        #[test]
        fn nothing_unsafe_is_ever_usable_or_shown(
            chars in prop::collection::vec(
                prop_oneof![
                    any::<char>(),
                    prop::sample::select(vec![
                        '\u{1b}', '\u{7}', '\n', '\u{7f}', '\u{9b}', '\u{61c}', '\u{200f}',
                        '\u{202e}', '\u{2066}',
                    ]),
                ],
                0..12,
            ),
        ) {
            let url: String = chars.into_iter().collect();
            match vet(&url) {
                Ok(usable) => {
                    prop_assert_eq!(usable.as_str(), url.as_str());
                    prop_assert!(!url.chars().any(unsafe_char));
                }
                Err(shown) => {
                    prop_assert!(url.chars().any(unsafe_char));
                    prop_assert!(!shown.chars().any(unsafe_char));
                }
            }
        }

        #[test]
        fn the_url_is_always_the_last_argument_and_never_split(
            command in "[ \t]{0,2}([!-~]{1,8}[ \t]{1,3}){1,4}",
            url in "[ -~\u{a0}-\u{2ff}]{0,40}",
        ) {
            let args = argv(&command, usable(&url)).unwrap();
            let fixed: Vec<&str> = command.split_whitespace().collect();
            prop_assert_eq!(args.len(), fixed.len() + 1);
            prop_assert_eq!(&args[..fixed.len()], &fixed[..]);
            prop_assert_eq!(args.last().unwrap(), &url);
        }
    }

    #[test]
    fn the_command_is_split_on_whitespace_and_the_url_appended() {
        assert_eq!(
            argv(
                "  opener --flag\t -x ",
                usable("https://e.org/a b; rm -rf ~")
            ),
            Some(vec![
                "opener".to_owned(),
                "--flag".to_owned(),
                "-x".to_owned(),
                "https://e.org/a b; rm -rf ~".to_owned(),
            ])
        );
    }

    #[test]
    fn no_command_gives_no_arguments() {
        assert_eq!(argv("", usable("https://e.org")), None);
        assert_eq!(argv(" \t ", usable("https://e.org")), None);
    }

    #[test]
    fn a_program_is_run_for_http_https_and_mailto_only_in_any_case() {
        for url in [
            "http://e.org",
            "https://e.org",
            "mailto:a@b.c",
            "HTTP://E.ORG",
            "Https://e.org",
            "MAILTO:a@b.c",
        ] {
            assert!(runs(usable(url)), "{url}");
        }
        for url in [
            "ftp://h.example/f",
            "ftps://h.example/f",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "httpx://e.org",
            "http",
            "https//e.org",
            "",
            "-http://e.org",
            " http://e.org",
        ] {
            assert!(!runs(usable(url)), "{url}");
        }
    }
}
