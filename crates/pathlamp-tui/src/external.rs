//! The external URL policy: what the client does with the URL of a
//! link that `nav.follow` reports as `kind = "external"` (P44).
//!
//! `view.follow` calls [`follow`], whoever called it: `enter` on a
//! focused link, a hint, or the command itself. The option
//! `nav.external_open` then decides:
//!
//! * `copy` dispatches `clip.copy` with the URL and tells `copied:
//!   <url>`, or what `clip.copy` said when it refused.
//! * `command` starts the program of `nav.external_command` with the
//!   URL as its last argument, for an `http`, `https` or `mailto` URL;
//!   any other is shown and nothing is started. It never copies.
//! * `ask` holds a [`Question`], drawn on the status row ([`draw`]),
//!   and does nothing else. While it is open the `ask` key context is
//!   on top of the stack ([`apply`], [`release`]), where every key is
//!   bound to `view.answer`: `y` to `answer=yes`, which does what
//!   `copy` does, any other to `answer=no`, which does nothing. It
//!   never starts the program. The question is about a link of the
//!   document shown: it ends when the view shows another
//!   ([`crate::view::follow`]).
//!
//! The URL is file content. One function, [`vet`], decides whether it
//! may be used; [`copy`] and [`run`] are the only places that hand a
//! URL on, and both take what `vet` returns. Nothing here starts a
//! program but [`run`], and only the one the reader configured.

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::{Session, SocketSlot};
use pathlamp_text::{is_unsafe_in_url, sanitise_line};
use ratatui::buffer::Buffer;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::status::{clean, ellipsis, text_width, truncate_right};
use crate::style::cell_style;
use crate::view::ViewState;

/// What `ask` waits for an answer to: whether to copy `url`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Question {
    /// The URL as the link gives it: not vetted until the answer is yes.
    url: String,
}

/// The option `name`, as text; empty when it has no text value.
fn option(context: &mut Context<'_, ViewState>, name: &str) -> String {
    context
        .dispatch("config.get", json!({ "name": name }))
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Applies the policy of `nav.external_open` to `url`, the URL of the
/// external link just followed, and tells the outcome in the message
/// line.
pub(crate) fn follow(context: &mut Context<'_, ViewState>, url: &str) {
    let message = match option(context, "nav.external_open").as_str() {
        "copy" => Some(copy(context, url)),
        "command" => Some(run(context, url)),
        "ask" => {
            context.state_mut().question = Some(Question {
                url: url.to_owned(),
            });
            None
        }
        // No policy to read: the URL is shown and nothing is done.
        _ => Some(url.to_owned()),
    };
    context.state_mut().set_message(message);
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Answer {
    Yes,
    No,
}

#[derive(Deserialize, JsonSchema)]
struct AnswerParams {
    /// `yes` does what was asked about, `no` does nothing.
    answer: Answer,
}

/// Registers `view.answer`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "view.answer",
            Layer::View,
            Stability::Unstable,
            "Answers the yes/no question the view has open, and closes it. \
             The one question there is asks whether to copy the URL of an \
             external link just followed (`nav.external_open` is `ask`): \
             `answer` `yes` copies it as the `copy` policy does, tells the \
             outcome in the message line and returns what `view.follow` \
             returned for the link (`kind` `external` and the `url`); `no` \
             does nothing and returns an empty object. The keys of the \
             `ask` key context call it. Error 1002 (view.no_question) when \
             no question is open.",
        ),
        |context: &mut Context<'_, ViewState>, params: AnswerParams| {
            let Some(question) = context.state_mut().question.take() else {
                return Err(Error::nothing_to_do(
                    "view.no_question",
                    "no question is open",
                ));
            };
            match params.answer {
                Answer::Yes => {
                    let message = copy(context, &question.url);
                    context.state_mut().set_message(Some(message));
                    Ok::<Value, Error>(json!({ "kind": "external", "url": question.url }))
                }
                Answer::No => {
                    context.state_mut().set_message(None);
                    Ok(json!({}))
                }
            }
        },
    )
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// Takes the `ask` context off the key stack, if the front end put it
/// there: before the layers under it sync.
pub(crate) fn release(session: &mut Session) {
    if std::mem::take(&mut view_of(session).ask_applied) {
        session.key_contexts_mut().pop();
    }
}

/// Puts the `ask` context on top of the key stack while a question is
/// open: after everything else, so that the next key is its answer
/// whatever else is going on.
pub(crate) fn apply(session: &mut Session) {
    let view = view_of(session);
    if view.question.is_some() {
        view.ask_applied = true;
        session
            .key_contexts_mut()
            .push("ask".parse().expect("`ask` is a key context"));
    }
}

/// What the message line says of a URL that [`vet`] refused.
fn refused(shown: &str) -> String {
    format!("refused: {shown} (a control character in the URL)")
}

/// The `copy` action: `clip.copy` with the URL, by name, so that the
/// clipboard policy decides the mechanism. Returns what to tell.
fn copy(context: &mut Context<'_, ViewState>, url: &str) -> String {
    let usable = match vet(url) {
        Ok(usable) => usable,
        Err(shown) => return refused(&shown),
    };
    match context.dispatch("clip.copy", json!({ "text": usable.as_str() })) {
        Ok(_) => format!("copied: {}", usable.as_str()),
        Err(error) => error.message().to_owned(),
    }
}

/// The `command` action: starts the program of `nav.external_command`
/// with the URL, and does not wait for it. Returns what to tell.
fn run(context: &mut Context<'_, ViewState>, url: &str) -> String {
    let usable = match vet(url) {
        Ok(usable) => usable,
        Err(shown) => return refused(&shown),
    };
    if !runs(usable) {
        return usable.as_str().to_owned();
    }
    let command = option(context, "nav.external_command");
    let Some(argv) = argv(&command, usable) else {
        return "nav.external_command is empty: there is no program to start".to_owned();
    };
    let env = context
        .other_state::<SocketSlot>()
        .map(|slot| slot.environment())
        .unwrap_or_default();
    match pathlamp_platform::spawn::start(&argv, &env) {
        Ok(()) => format!("started {}: {}", argv[0], usable.as_str()),
        Err(error) => error.to_string(),
    }
}

/// Draws the open question of `view` on row `y` of `buffer`, in place
/// of the status line: `copy <url>? y/n`. The URL is sanitised and cut
/// at its end so that the question itself always fits.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, y: u16) {
    let Some(question) = &view.question else {
        return;
    };
    let width = usize::from(buffer.area.width);
    let style = cell_style(&view.theme.resolve("status"));
    buffer.set_string(0, y, " ".repeat(width), style);
    let text = ask_line(
        &question.url,
        width.saturating_sub(2),
        ellipsis(view.glyphs),
    );
    buffer.set_stringn(1, y, text, width.saturating_sub(1), style);
}

/// The question about `url` in `room` columns.
fn ask_line(url: &str, room: usize, ellipsis: &str) -> String {
    const LEAD: &str = "copy ";
    const TAIL: &str = "? y/n";
    let room = room.saturating_sub(text_width(LEAD) + text_width(TAIL));
    format!(
        "{LEAD}{}{TAIL}",
        truncate_right(&clean(url), room, ellipsis)
    )
}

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

/// Decides what `url` may be used for. A URL is usable exactly when it holds
/// no character [`is_unsafe_in_url`] names: no control character and no
/// bidirectional control or mark. Any other
/// is refused, and the error is the form to show: the URL as the
/// message line would draw it.
pub(crate) fn vet(url: &str) -> Result<Usable<'_>, String> {
    if url.chars().any(is_unsafe_in_url) {
        Err(sanitise_line(url)
            .chars()
            .map(|c| if is_unsafe_in_url(c) { '\u{fffd}' } else { c })
            .collect())
    } else {
        Ok(Usable(url))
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
            || matches!(
                c,
                '\u{61c}'
                    | '\u{200e}'
                    | '\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{e0000}'..='\u{e007f}'
            )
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

    #[test]
    fn a_tag_character_url_is_refused_and_agrees_with_the_property() {
        let url = "\u{e0000}";
        match vet(url) {
            Ok(_) => panic!("a tag character was usable"),
            Err(shown) => {
                assert!(url.chars().any(unsafe_char));
                assert!(!shown.chars().any(unsafe_char));
            }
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
                        '\u{202e}', '\u{2066}', '\u{e0041}',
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
    fn the_question_keeps_its_end_whatever_the_url() {
        assert_eq!(
            ask_line("https://e.org", 40, "\u{2026}"),
            "copy https://e.org? y/n"
        );
        let long = format!("https://e.org/{}", "\u{4e2d}".repeat(60));
        for room in 12..60 {
            let line = ask_line(&long, room, "\u{2026}");
            assert!(text_width(&line) <= room, "{room}: {line}");
            assert!(
                line.starts_with("copy ") && line.ends_with("\u{2026}? y/n"),
                "{line}"
            );
        }
        assert_eq!(
            ask_line("https://e.org/a\u{1b}[2Jb", 40, "\u{2026}"),
            "copy https://e.org/a\u{fffd}[2Jb? y/n"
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
