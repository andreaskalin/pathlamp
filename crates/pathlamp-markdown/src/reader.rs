//! What the parser takes for one thing in a text of spans before it looks for
//! anything in it: tags, addresses in angle brackets, and what is behind the
//! text of a link.
//!
//! comrak has no way to ask this of it, so its rules are written down again
//! here, and the tests ask it whether they are the same ones. Each function
//! gives the byte offset right after what it finds.

/// The openers that nothing closes: the parser does not look for the end of a
/// later one of the same kind.
#[derive(Debug, Default)]
pub(crate) struct Unclosed {
    comment: bool,
    cdata: bool,
    declaration: bool,
    instruction: bool,
}

/// The end of the tag, comment or address in angle brackets that starts at the
/// `<` at `at` of `s`, if one does.
pub(crate) fn angle(s: &str, at: usize, unclosed: &mut Unclosed) -> Option<usize> {
    let from = at + 1;
    let rest = &s.as_bytes()[from..];
    let len = uri(rest).or_else(|| email(rest)).or_else(|| match rest {
        [b'!', ..] if !unclosed.comment => markup(rest, unclosed),
        [b'?', ..] => once(&mut unclosed.instruction, || instruction(rest)),
        _ => tag(rest),
    })?;
    Some(from + len)
}

/// What `find` finds, unless it has found nothing before.
fn once(unclosed: &mut bool, find: impl FnOnce() -> Option<usize>) -> Option<usize> {
    let end = if *unclosed { None } else { find() };
    *unclosed |= end.is_none();
    end
}

/// The bytes at the start of `s` that `is` holds for.
fn run(s: &[u8], is: impl Fn(u8) -> bool) -> usize {
    s.iter().take_while(|&&b| is(b)).count()
}

/// Whether `b` is a blank to the parser, at the ends of a line and of an
/// address without brackets.
pub(crate) fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// Whether `b` is a blank within a tag and the target of a link: a vertical tab
/// and a form feed are too.
fn is_blank_in_markup(b: u8) -> bool {
    matches!(b, b' ' | b'\t'..=b'\r')
}

fn blanks(s: &[u8]) -> usize {
    run(s, is_blank_in_markup)
}

/// An address with its scheme, after the `<`.
fn uri(s: &[u8]) -> Option<usize> {
    let scheme = run(s, |b| b.is_ascii_alphanumeric() || b".+-".contains(&b));
    if !s.first()?.is_ascii_alphabetic() || !(2..=32).contains(&scheme) {
        return None;
    }
    let path = s[scheme..].strip_prefix(b":")?;
    // A NUL is no control character here: the parser reads it as U+FFFD.
    let path = run(path, |b| (b > b' ' || b == 0) && b != b'<' && b != b'>');
    let end = scheme + 1 + path;
    (s.get(end) == Some(&b'>')).then_some(end + 1)
}

/// An e-mail address, after the `<`.
fn email(s: &[u8]) -> Option<usize> {
    let name = run(s, |b| {
        b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&b)
    });
    if name == 0 || s.get(name) != Some(&b'@') {
        return None;
    }
    let host = &s[name + 1..];
    let len = run(host, |b| b.is_ascii_alphanumeric() || b"-.".contains(&b));
    let is_label = |label: &[u8]| {
        (1..=63).contains(&label.len()) && !label.starts_with(b"-") && !label.ends_with(b"-")
    };
    let is_host = host[..len].split(|&b| b == b'.').all(is_label);
    (is_host && host.get(len) == Some(&b'>')).then_some(name + 1 + len + 1)
}

/// A comment, a CDATA section or a declaration, after the `<`.
fn markup(s: &[u8], unclosed: &mut Unclosed) -> Option<usize> {
    if let Some(comment) = s.strip_prefix(b"!--") {
        return match comment {
            [b'>', ..] => Some(4),
            [b'-', b'>', ..] => Some(5),
            _ => once(&mut unclosed.comment, || Some(3 + closer(comment, b'-')?)),
        };
    }
    if s.get(1) == Some(&b'[') {
        const OPEN: usize = b"![CDATA[".len();
        let open = s.get(..OPEN)?;
        return if open.eq_ignore_ascii_case(b"![CDATA[") {
            once(&mut unclosed.cdata, || {
                Some(OPEN + closer(&s[OPEN..], b']')?)
            })
        } else {
            None
        };
    }
    let name = 1 + run(&s[1..], |b| b.is_ascii_uppercase());
    if name == 1 || blanks(&s[name..]) == 0 {
        return None;
    }
    once(&mut unclosed.declaration, || {
        let end = s.iter().position(|&b| b == b'>')?;
        Some(end + 1)
    })
}

/// The end of two `mark`s and a `>` in `s`. The two before anything else are a
/// part of the text with what is after them, so that three `mark`s and a `>`
/// are no end.
fn closer(s: &[u8], mark: u8) -> Option<usize> {
    let mut at = 0;
    loop {
        at += run(&s[at..], |b| b != mark);
        at += match s[at..] {
            [_, second, ..] if second != mark => 2,
            [_, _, b'>', ..] => return Some(at + 3),
            [_, _, _, ..] => 3,
            _ => return None,
        };
    }
}

/// A processing instruction, after the `<`.
fn instruction(s: &[u8]) -> Option<usize> {
    let mut at = 1;
    loop {
        at += run(&s[at..], |b| b != b'?');
        match s.get(at + 1)? {
            b'>' => return Some(at + 2),
            _ => at += 2,
        }
    }
}

/// A tag that opens or closes, after the `<`.
fn tag(s: &[u8]) -> Option<usize> {
    let closes = usize::from(s.first() == Some(&b'/'));
    if !s.get(closes)?.is_ascii_alphabetic() {
        return None;
    }
    let is_name = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
    let mut at = closes + run(&s[closes..], is_name);
    if closes == 0 {
        while let Some(len) = attribute(&s[at..])? {
            at += len;
        }
    }
    at += blanks(&s[at..]);
    if closes == 0 && s.get(at) == Some(&b'/') {
        at += 1;
    }
    (s.get(at) == Some(&b'>')).then_some(at + 1)
}

/// The length of the attribute that `s` starts with, the blanks before it
/// included, or `Some(None)` if it starts with none. `None` if it is broken.
fn attribute(s: &[u8]) -> Option<Option<usize>> {
    let name = blanks(s);
    let starts = |b: &u8| b.is_ascii_alphabetic() || b"_:".contains(b);
    if name == 0 || !s.get(name).is_some_and(starts) {
        return Some(None);
    }
    let is_name = |b: u8| b.is_ascii_alphanumeric() || b"_:.-".contains(&b);
    let end = name + run(&s[name..], is_name);
    let equals = end + blanks(&s[end..]);
    if s.get(equals) != Some(&b'=') {
        return Some(Some(end));
    }
    let value = equals + 1 + blanks(&s[equals + 1..]);
    let len = match s.get(value)? {
        quote @ (b'"' | b'\'') => {
            let text = run(&s[value + 1..], |b| b != *quote);
            s.get(value + 1 + text)?;
            text + 2
        }
        _ => run(&s[value..], |b| {
            !is_blank_in_markup(b) && !b"\"'=<>`".contains(&b)
        }),
    };
    (len > 0).then_some(Some(value + len))
}

/// The end of the address and title of a link, its `)` included, that start at
/// the `(` at `at` of `s`.
pub(crate) fn target(s: &str, at: usize) -> Option<usize> {
    let s = s.as_bytes();
    let start = at + 1 + blanks(s.get(at + 1..)?);
    if start >= s.len() {
        return None;
    }
    let address = start + address(&s[start..])?;
    let after = address + blanks(&s[address..]);
    let title = if after > address {
        after + title(&s[after..])
    } else {
        after
    };
    let end = title + blanks(&s[title..]);
    (s.get(end) == Some(&b')')).then_some(end + 1)
}

fn address(s: &[u8]) -> Option<usize> {
    let mut at = 0;
    if s.first() == Some(&b'<') {
        at += 1;
        loop {
            match s.get(at)? {
                b'>' => break,
                b'\n' | b'<' => return None,
                b'\\' => at += 2,
                _ => at += 1,
            }
        }
        // Not the last byte of the text.
        return (at + 1 < s.len()).then_some(at + 1);
    }
    let mut open = 0;
    while let Some(&b) = s.get(at) {
        match b {
            b'\\' if s.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 1,
            b'(' if open == 32 => return None,
            b'(' => open += 1,
            b')' if open == 0 => break,
            b')' => open -= 1,
            // A NUL is not one of these, as above.
            _ if b == b' ' || b.is_ascii_control() && b != 0 => break,
            _ => {}
        }
        at += 1;
    }
    let is_blank_first = at == 0 && s.first() != Some(&b')');
    (open == 0 && !is_blank_first).then_some(at)
}

/// The length of the title that `s` starts with, 0 without one. A mark after a
/// backslash ends it only if no later one does.
fn title(s: &[u8]) -> usize {
    let (open, close) = match s.first() {
        Some(&quote @ (b'"' | b'\'')) => (quote, quote),
        Some(b'(') => (b'(', b')'),
        _ => return 0,
    };
    let mut end = 0;
    for at in 1..s.len() {
        let escaped = at > 1 && s[at - 1] == b'\\';
        if s[at] == close {
            end = at + 1;
        }
        if (s[at] == close || s[at] == open) && !escaped {
            break;
        }
    }
    end
}

/// The label in square brackets that starts at `at` of `s`, without them, and
/// its end.
pub(crate) fn label(s: &str, at: usize) -> Option<(&str, usize)> {
    const LONGEST: usize = 1000;
    let bytes = s.as_bytes();
    if bytes.get(at) != Some(&b'[') {
        return None;
    }
    let from = at + 1;
    let mut end = from;
    loop {
        match bytes.get(end)? {
            b']' => return Some((s[from..end].trim(), end + 1)),
            b'[' => return None,
            b'\\' if bytes.get(end + 1).is_some_and(u8::is_ascii_punctuation) => end += 2,
            _ => end += 1,
        }
        if end - from > LONGEST {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use comrak::Arena;
    use comrak::nodes::NodeValue;
    use proptest::prelude::*;

    /// The end of the span that comrak finds after the first `before` bytes of
    /// `s`, if it is one of those that `is` tells, on the first line.
    fn in_comrak(s: &str, before: usize, is: fn(&NodeValue) -> bool) -> Option<usize> {
        let arena = Arena::new();
        let root = comrak::parse_document(&arena, s, &crate::options());
        let paragraph = root.first_child()?;
        paragraph.children().find_map(|node| {
            let ast = node.data();
            let place = ast.sourcepos;
            let found = is(&ast.value) && place.start.column == before + 1;
            found.then_some(place.end.column)
        })
    }

    fn angle_of(s: &str) -> Option<usize> {
        angle(s, 1, &mut Unclosed::default())
    }

    fn is_angle(value: &NodeValue) -> bool {
        matches!(value, NodeValue::HtmlInline(_) | NodeValue::Link(_))
    }

    fn is_link(value: &NodeValue) -> bool {
        matches!(value, NodeValue::Link(_))
    }

    #[test]
    fn tags_and_addresses_end_at_their_own_bracket() {
        for (s, end) in [
            ("a<b>c", Some(4)),
            ("a<b t=\"$x$>\" u='>' v=w/>c", Some(24)),
            ("a</b >c", Some(6)),
            ("a<b t=\"x\"u>c", None),
            ("a<http://a.b/$x$>c", Some(17)),
            ("a<b@c.de>f", Some(9)),
            ("a<!-- > -->c", Some(11)),
            ("a<?x > ?>c", Some(9)),
            ("a<!X y>c", Some(7)),
            ("a<!x y>c", None),
            ("a<![CDATA[>]]>c", Some(14)),
            ("a<b c", None),
            ("a< b>", None),
        ] {
            assert_eq!(angle_of(s), end, "{s:?}");
            assert_eq!(in_comrak(s, 1, is_angle), end, "{s:?}");
        }
    }

    #[test]
    fn only_the_first_opener_that_is_not_closed_is_looked_for() {
        let mut unclosed = Unclosed::default();
        assert_eq!(angle("<!-- <!-- x", 0, &mut unclosed), None);
        assert!(unclosed.comment);
        assert_eq!(angle("<!-- <!-- x", 5, &mut unclosed), None);
    }

    #[test]
    fn a_target_ends_at_its_parenthesis() {
        for (s, end) in [
            ("[a](u$x$)b", Some(9)),
            ("[a](u(v)w)b", Some(10)),
            ("[a](<u )> \"t )\" )b", Some(17)),
            ("[a]()b", Some(5)),
            ("[a](u v)b", None),
            ("[a](u 't\\' v')b", Some(14)),
            ("[a](u \"t\"v)", None),
            ("[a](u", None),
        ] {
            assert_eq!(target(s, 3), end, "{s:?}");
            assert_eq!(in_comrak(s, 0, is_link), end, "{s:?}");
        }
    }

    #[test]
    fn a_label_has_no_bracket_in_it_but_an_escaped_one() {
        assert_eq!(label("a[ b\\] ]c", 1), Some(("b\\]", 8)));
        assert_eq!(label("a[b[c]", 1), None);
        assert_eq!(label("ab]", 1), None);
        assert_eq!(label(&format!("[{}]", "a".repeat(1001)), 0), None);
    }

    /// A NUL is no blank and no end of anything, as to comrak.
    #[test]
    fn a_nul_is_part_of_an_address() {
        for (s, end) in [("a<http://a\0b>c", Some(13)), ("a<ab:\0$x$>c", Some(10))] {
            assert_eq!(angle_of(s), end, "{s:?}");
            assert_eq!(in_comrak(s, 1, is_angle), end, "{s:?}");
        }
        for (s, end) in [
            ("[a](u\0)b", Some(7)),
            ("[a](\0$x$)b", Some(9)),
            ("[a](u\0 \"$x$\")b", Some(13)),
        ] {
            assert_eq!(target(s, 3), end, "{s:?}");
            assert_eq!(in_comrak(s, 0, is_link), end, "{s:?}");
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        #[test]
        fn an_angle_bracket_is_read_as_comrak_reads_it(
            pieces in prop::collection::vec(prop::sample::select(&[
                "b", "B1", " ", " ", "\t", "\x0b", "\x0c", "/", ">", ">", "=", "\"", "'", "!", "!--", "--",
                "-", "?", "[CDATA[", "[cData[", "]", "]]>", "-->", "?>", "http:", "x@y", ".z", "é",
                "$", "_", ":", "\\", "<", "`", "\0",
            ][..]), 0..10),
        ) {
            let s = format!("a<{}", pieces.concat());
            prop_assert_eq!(angle_of(&s), in_comrak(&s, 1, is_angle), "{:?}", s);
        }

        #[test]
        fn a_target_is_read_as_comrak_reads_it(
            pieces in prop::collection::vec(prop::sample::select(&[
                "u", " ", " ", "\x0b", "\x0c", "\"", "\"", "'", "(", ")", ")", "\\", "<", ">", "$", "é", "\t", "\0",
            ][..]), 0..12),
        ) {
            let s = format!("[a]({}", pieces.concat());
            prop_assert_eq!(target(&s, 3), in_comrak(&s, 0, is_link), "{:?}", s);
        }
    }
}
