//! Command strings: `method key=value key2="a value"`.
//!
//! One parser and one formatter, shared by the command line, key bindings
//! and the prompt.
//!
//! # Rules
//!
//! * The first token is the method: `namespace.verb`, lower-case snake
//!   case (`nav.back`, `doc.open_path`), exactly one dot.
//! * Every further token is `key=value`. Keys are lower-case snake case
//!   (`[a-z][a-z0-9_]*`); a key given twice is an error.
//! * Tokens are separated by whitespace. Quoting is shell-like and may
//!   start anywhere in a value (`k="a b"c` is `a bc`): single quotes are
//!   literal; inside double quotes `\"` and `\\` are escapes and any other
//!   backslash is literal. Outside quotes a backslash is literal.
//! * After quote removal, a value that is valid JSON is that JSON value
//!   (`count=3` is the number 3); anything else is a string (`path=a.md`).
//!   To force a string, quote it as JSON: `path='"3"'`.

use serde_json::{Map, Value};
use std::fmt;

/// A malformed command string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandStringError {
    message: String,
    position: usize,
    token: String,
}

impl CommandStringError {
    /// What is wrong, in plain words.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Byte offset in the input where the offending token starts.
    pub fn position(&self) -> usize {
        self.position
    }

    /// The offending token, as written in the input.
    pub fn token(&self) -> &str {
        &self.token
    }
}

impl fmt::Display for CommandStringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at byte {} (`{}`)",
            self.message, self.position, self.token
        )
    }
}

impl std::error::Error for CommandStringError {}

/// Splits a command string into a method name and a JSON object of parameters.
pub fn parse_command_string(input: &str) -> Result<(String, Value), CommandStringError> {
    let mut chars = input.char_indices().peekable();
    skip_whitespace(&mut chars);
    let Some(&(start, _)) = chars.peek() else {
        return Err(error("empty command, expected a method name", 0, input));
    };
    let method = take_until_whitespace(input, start, &mut chars);
    check_method(method, start)?;
    let mut params = Map::new();
    loop {
        skip_whitespace(&mut chars);
        let Some(&(start, _)) = chars.peek() else {
            break;
        };
        let mut key_end = input.len();
        let mut has_equals = false;
        while let Some(&(i, c)) = chars.peek() {
            if c == '=' || c.is_whitespace() {
                key_end = i;
                has_equals = c == '=';
                break;
            }
            chars.next();
        }
        let key = &input[start..key_end];
        check_key(key, has_equals, start)?;
        chars.next();
        let mut text = String::new();
        while let Some(&(_, c)) = chars.peek() {
            if c.is_whitespace() {
                break;
            }
            chars.next();
            match c {
                '\'' => loop {
                    match chars.next() {
                        Some((_, '\'')) => break,
                        Some((_, c)) => text.push(c),
                        None => return Err(unterminated(input, start)),
                    }
                },
                '"' => loop {
                    match chars.next() {
                        Some((_, '"')) => break,
                        Some((_, '\\')) => match chars.peek() {
                            Some(&(_, e @ ('"' | '\\'))) => {
                                chars.next();
                                text.push(e);
                            }
                            Some(_) => text.push('\\'),
                            None => return Err(unterminated(input, start)),
                        },
                        Some((_, c)) => text.push(c),
                        None => return Err(unterminated(input, start)),
                    }
                },
                c => text.push(c),
            }
        }
        let end = chars.peek().map_or(input.len(), |&(i, _)| i);
        insert(&mut params, key, text, start, &input[start..end])?;
    }
    Ok((method.to_string(), Value::Object(params)))
}

/// Like [`parse_command_string`], for a command already split into
/// tokens, as a shell passes it in `argv`: `args` are the `key=value`
/// tokens after `method`. The same method, key and value rules apply;
/// there is no quote processing, because the shell has removed the
/// quotes already (`path=my file.md` is one token). A key ends at the
/// first `=`. An error's [`position`](CommandStringError::position) is
/// the index of the offending token: 0 for the method, 1 for the first
/// of `args`.
pub fn parse_command_args(
    method: &str,
    args: &[impl AsRef<str>],
) -> Result<(String, Value), CommandStringError> {
    if method.is_empty() {
        return Err(error("empty command, expected a method name", 0, method));
    }
    check_method(method, 0)?;
    let mut params = Map::new();
    for (index, token) in args.iter().map(AsRef::as_ref).enumerate() {
        let position = index + 1;
        let (key, text) = match token.split_once('=') {
            Some((key, text)) => (key, text),
            None => (token, ""),
        };
        check_key(key, token.contains('='), position)?;
        insert(&mut params, key, text.to_string(), position, token)?;
    }
    Ok((method.to_string(), Value::Object(params)))
}

fn check_method(method: &str, position: usize) -> Result<(), CommandStringError> {
    if is_valid_method(method) {
        Ok(())
    } else {
        Err(error(
            "invalid method, expected `namespace.verb` in lower-case snake case",
            position,
            method,
        ))
    }
}

fn check_key(key: &str, has_equals: bool, position: usize) -> Result<(), CommandStringError> {
    if !has_equals {
        return Err(error(
            "expected `key=value`, the token has no `=`",
            position,
            key,
        ));
    }
    if !is_valid_key(key) {
        return Err(error(
            "invalid key, expected lower-case snake case",
            position,
            key,
        ));
    }
    Ok(())
}

/// Adds `key` with the value read from `text` (JSON if it is valid
/// JSON, otherwise the string itself); a key given twice is an error.
fn insert(
    params: &mut Map<String, Value>,
    key: &str,
    text: String,
    position: usize,
    token: &str,
) -> Result<(), CommandStringError> {
    let value = serde_json::from_str(&text).unwrap_or(Value::String(text));
    if params.insert(key.to_string(), value).is_some() {
        return Err(error("duplicate key", position, token));
    }
    Ok(())
}

type Chars<'a> = std::iter::Peekable<std::str::CharIndices<'a>>;

fn skip_whitespace(chars: &mut Chars) {
    while chars.next_if(|&(_, c)| c.is_whitespace()).is_some() {}
}

fn take_until_whitespace<'a>(input: &'a str, start: usize, chars: &mut Chars) -> &'a str {
    let mut end = input.len();
    while let Some(&(i, c)) = chars.peek() {
        if c.is_whitespace() {
            end = i;
            break;
        }
        chars.next();
    }
    &input[start..end]
}

fn error(message: &str, position: usize, token: &str) -> CommandStringError {
    CommandStringError {
        message: message.to_string(),
        position,
        token: token.to_string(),
    }
}

fn unterminated(input: &str, start: usize) -> CommandStringError {
    error("unterminated quote", start, &input[start..])
}

fn is_snake(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_valid_key(key: &str) -> bool {
    is_snake(key)
}

fn is_valid_method(method: &str) -> bool {
    method
        .split_once('.')
        .is_some_and(|(ns, verb)| is_snake(ns) && is_snake(verb))
}

/// Writes a command string that [`parse_command_string`] reads back as the
/// same method and parameters, using the least quoting that round-trips.
///
/// `params` should be a JSON object; any other value is written as no
/// parameters. Keys must be valid keys (see the module rules).
pub fn format_command_string(method: &str, params: &Value) -> String {
    let mut out = method.to_string();
    if let Value::Object(map) = params {
        for (key, value) in map {
            out.push(' ');
            out.push_str(key);
            out.push('=');
            out.push_str(&quote(&value_text(value)));
        }
    }
    out
}

/// The text that parses back to `value` once quotes are removed.
fn value_text(value: &Value) -> String {
    match value {
        Value::String(s) if serde_json::from_str::<Value>(s).is_ok() => value.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Quotes `text` only when a bare token would not read back as `text`.
fn quote(text: &str) -> String {
    let bare = !text.is_empty()
        && !text
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '\'' | '"' | '\\'));
    if bare {
        text.to_string()
    } else if !text.contains('\'') {
        format!("'{text}'")
    } else {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    fn ok(input: &str) -> (String, Value) {
        parse_command_string(input).unwrap()
    }

    fn err(input: &str) -> CommandStringError {
        parse_command_string(input).unwrap_err()
    }

    #[test]
    fn number_value_is_json_number() {
        assert_eq!(
            ok("nav.back count=2"),
            ("nav.back".into(), json!({"count": 2}))
        );
    }

    #[test]
    fn non_json_value_is_string() {
        assert_eq!(
            ok("doc.open path=a.md"),
            ("doc.open".into(), json!({"path": "a.md"}))
        );
    }

    #[test]
    fn json_string_in_quotes_stays_string() {
        assert_eq!(ok(r#"doc.open path='"3"'"#).1, json!({"path": "3"}));
    }

    #[test]
    fn view_scroll_lines_is_number() {
        assert_eq!(ok("view.scroll lines=5").1, json!({"lines": 5}));
    }

    #[test]
    fn quoted_space_is_one_pair() {
        assert_eq!(
            ok(r#"doc.open path="my file.md""#).1,
            json!({"path": "my file.md"})
        );
        assert_eq!(
            ok("doc.open path='my file.md' n=1").1,
            json!({"path": "my file.md", "n": 1})
        );
    }

    #[test]
    fn bare_method_gives_empty_object() {
        assert_eq!(ok("nav.back"), ("nav.back".into(), json!({})));
        assert_eq!(ok("  nav.back  "), ("nav.back".into(), json!({})));
    }

    #[test]
    fn literals_are_json() {
        assert_eq!(
            ok("a.b x=true y=null z=-1.5 w=[1,2]").1,
            json!({"x": true, "y": null, "z": -1.5, "w": [1, 2]})
        );
    }

    #[test]
    fn structured_values_when_quoted() {
        assert_eq!(
            ok(r#"a.b range='{"start":{"line":1}}' names='["a b","c"]'"#).1,
            json!({"range": {"start": {"line": 1}}, "names": ["a b", "c"]})
        );
    }

    #[test]
    fn quotes_may_appear_mid_token() {
        assert_eq!(ok(r#"a.b k="x y"z"#).1, json!({"k": "x yz"}));
        assert_eq!(ok(r#"a.b k=a'b c'"d e""#).1, json!({"k": "ab cd e"}));
    }

    #[test]
    fn double_quote_escapes() {
        assert_eq!(ok(r#"a.b k="a\"b\\c\d""#).1, json!({"k": "a\"b\\c\\d"}));
        assert_eq!(ok(r#"a.b k='a\b'"#).1, json!({"k": "a\\b"}));
    }

    #[test]
    fn value_may_contain_equals_and_be_empty() {
        assert_eq!(ok("a.b k=x=y e=").1, json!({"k": "x=y", "e": ""}));
    }

    #[test]
    fn unterminated_quote_is_an_error() {
        for input in [r#"a.b k="abc"#, "a.b k='abc", r#"a.b k="abc\"#] {
            let e = err(input);
            assert!(e.message().contains("unterminated"), "{e}");
            assert_eq!(e.position(), 4, "{input}");
        }
        assert_eq!(err("a.b x=1 k='abc").position(), 8);
    }

    #[test]
    fn key_without_equals_is_an_error() {
        let e = err("a.b count");
        assert!(e.message().contains("="), "{e}");
        assert_eq!(e.token(), "count");
        assert_eq!(e.position(), 4);
    }

    #[test]
    fn invalid_keys_are_errors() {
        for input in [
            "a.b =1",
            "a.b Count=1",
            "a.b 1x=1",
            "a.b 'k'=1",
            "a.b k-x=1",
        ] {
            let e = err(input);
            assert!(e.message().contains("key"), "{input}: {e}");
        }
    }

    #[test]
    fn duplicate_key_is_an_error() {
        let e = err("a.b k=1 k=2");
        assert!(e.message().contains("duplicate"), "{e}");
        assert_eq!(e.token(), "k=2");
        assert_eq!(e.position(), 8);
    }

    #[test]
    fn invalid_methods_are_errors() {
        for input in [
            "",
            "   ",
            "nav",
            "Nav.back",
            "nav.Back",
            "nav.back.x",
            ".back",
            "nav.",
            "k=1",
            "n-a.b",
            "nav.1x",
        ] {
            let e = err(input);
            assert!(
                e.message().contains("method") || e.message().contains("empty"),
                "{input}: {e}"
            );
        }
    }

    #[test]
    fn error_display_names_token() {
        assert!(err("a.b count").to_string().contains("count"));
    }

    #[test]
    fn format_minimal_quoting() {
        let f = |p: Value| format_command_string("doc.open", &p);
        assert_eq!(format_command_string("nav.back", &json!({})), "nav.back");
        assert_eq!(format_command_string("nav.back", &Value::Null), "nav.back");
        assert_eq!(f(json!({"path": "a.md", "n": 3})), "doc.open n=3 path=a.md");
        assert_eq!(
            f(json!({"path": "my file.md"})),
            "doc.open path='my file.md'"
        );
        assert_eq!(f(json!({"path": "3"})), r#"doc.open path='"3"'"#);
        assert_eq!(f(json!({"path": "true"})), r#"doc.open path='"true"'"#);
        assert_eq!(f(json!({"path": "null"})), r#"doc.open path='"null"'"#);
        assert_eq!(f(json!({"path": ""})), "doc.open path=''");
        assert_eq!(f(json!({"path": "it's"})), r#"doc.open path="it's""#);
        assert_eq!(
            f(json!({"path": "a\"b'c\\"})),
            r#"doc.open path="a\"b'c\\""#
        );
        assert_eq!(f(json!({"r": {"a": 1}})), r#"doc.open r='{"a":1}'"#);
        assert_eq!(f(json!({"l": [1, 2]})), "doc.open l=[1,2]");
    }

    #[test]
    fn format_round_trips_tricky_cases() {
        for v in [
            json!("3"),
            json!(""),
            json!(" 3 "),
            json!("a b"),
            json!("'"),
            json!("\""),
            json!("\\"),
            json!("\n"),
            json!("é 語"),
            json!("x=y"),
            json!(-0.5),
            json!(1e300),
            json!(["it's", "a \"b\""]),
            json!({"a": "'"}),
            json!(null),
            json!(false),
        ] {
            let p = json!({"k": v});
            let s = format_command_string("a.b", &p);
            assert_eq!(ok(&s), ("a.b".to_string(), p), "{s}");
        }
    }

    fn arb_json() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::from),
            any::<i64>().prop_map(Value::from),
            any::<u64>().prop_map(Value::from),
            // serde_json without `float_roundtrip` can be off by one ulp on
            // long shortest-form floats, so generate simple decimals only.
            any::<i32>().prop_map(|n| Value::from(f64::from(n) / 100.0)),
            any::<String>().prop_map(Value::from),
            "[a-z0-9 '\"\\\\=,.{}\\[\\]-]{0,12}".prop_map(Value::from),
            prop_oneof![
                Just("3"),
                Just("true"),
                Just("null"),
                Just("[1]"),
                Just("\"x\""),
                Just("")
            ]
            .prop_map(Value::from),
        ];
        leaf.prop_recursive(3, 24, 4, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
                prop::collection::btree_map(any::<String>(), inner, 0..4)
                    .prop_map(|m| Value::Object(m.into_iter().collect::<Map<_, _>>())),
            ]
        })
    }

    fn args(method: &str, args: &[&str]) -> Result<(String, Value), CommandStringError> {
        parse_command_args(method, args)
    }

    #[test]
    fn args_keep_spaces_without_quotes() {
        assert_eq!(
            args("doc.open", &["path=my file.md", "n=1"]),
            Ok(("doc.open".into(), json!({"path": "my file.md", "n": 1})))
        );
    }

    #[test]
    fn args_do_no_quote_processing() {
        assert_eq!(
            args("a.b", &["k='x'", r#"j="3""#]).unwrap().1,
            json!({"k": "'x'", "j": "3"})
        );
        assert_eq!(
            args("a.b", &[r#"range={"start":{"line":1}}"#]).unwrap().1,
            json!({"range": {"start": {"line": 1}}})
        );
    }

    #[test]
    fn args_errors_name_the_token_index() {
        let e = args("a.b", &["x=1", "count"]).unwrap_err();
        assert!(e.message().contains("="), "{e}");
        assert_eq!((e.position(), e.token()), (2, "count"));
        let e = args("a.b", &["x=1", "x=2"]).unwrap_err();
        assert!(e.message().contains("duplicate"), "{e}");
        assert_eq!((e.position(), e.token()), (2, "x=2"));
        assert!(args("a.b", &["K=1"]).unwrap_err().message().contains("key"));
        assert_eq!(args("Nav.back", &[] as &[&str]).unwrap_err().position(), 0);
        assert!(
            args("", &[] as &[&str])
                .unwrap_err()
                .message()
                .contains("empty")
        );
    }

    proptest! {
        /// On input without quotes or whitespace inside tokens, splitting
        /// on whitespace and parsing the tokens gives what parsing the
        /// joined string gives, success or failure.
        #[test]
        fn args_agree_with_the_string_parser(
            method in prop_oneof!["[a-z][a-z0-9_]{0,4}\\.[a-z][a-z0-9_]{0,4}", "[a-zA-Z.=_]{1,6}"],
            tokens in prop::collection::vec(
                prop_oneof![
                    ("[a-z][a-z0-9_]{0,3}", "[a-z0-9=,.:\\[\\]{}\\\\-]{0,8}")
                        .prop_map(|(k, v)| format!("{k}={v}")),
                    "[a-zA-Z0-9_=,.:\\[\\]{}\\\\-]{1,8}",
                ],
                0..5,
            ),
        ) {
            let joined = std::iter::once(method.clone())
                .chain(tokens.iter().cloned())
                .collect::<Vec<_>>()
                .join(" ");
            let from_string = parse_command_string(&joined);
            let from_args = parse_command_args(&method, &tokens);
            prop_assert_eq!(from_string.is_ok(), from_args.is_ok(), "{}", joined);
            prop_assert_eq!(from_string.ok(), from_args.ok(), "{}", joined);
        }

        #[test]
        fn parse_of_format_is_identity(
            ns in "[a-z][a-z0-9_]{0,6}",
            verb in "[a-z][a-z0-9_]{0,6}",
            params in prop::collection::btree_map("[a-z][a-z0-9_]{0,6}", arb_json(), 0..5),
        ) {
            let method = format!("{ns}.{verb}");
            let params = Value::Object(params.into_iter().collect());
            let s = format_command_string(&method, &params);
            prop_assert_eq!(parse_command_string(&s), Ok((method, params)), "{}", s);
        }
    }
}
