//! How many lines at the start of a paragraph are link reference
//! definitions, and where the `(...)` of a link ends.
//!
//! comrak takes the definitions out of the paragraph without saying so, and
//! ends some links at their destination. Both are read here once more, by the
//! rules comrak reads them by, from the text it reads them in (see
//! [`crate::joined`]). Its rules differ from CommonMark's in
//! small things (a destination in `<>` at the very end of the text is none),
//! and those are kept: a property below compares the two.

/// The longest label of a definition, in bytes.
const LONGEST_LABEL: usize = 1000;

/// The most parentheses open at once in a destination without `<>`.
const DEEPEST_PARENTHESES: usize = 32;

/// How many lines the definitions at the start of `content` take: the text
/// of a paragraph without what the blocks around it put before its lines.
pub(crate) fn definition_lines(content: &str) -> usize {
    line_count(&content[..definitions_end(content)])
}

/// The end of the last definition at the start of `content`.
fn definitions_end(content: &str) -> usize {
    let mut at = 0;
    while let Some(end) = definition_end(&content[at..]) {
        at += end;
    }
    at
}

/// The end, after its line ending, of the definition `s` starts with.
fn definition_end(s: &str) -> Option<usize> {
    let colon = label_end(s)?;
    if s.as_bytes().get(colon) != Some(&b':') {
        return None;
    }
    let destination = destination_end(s, skip_gap(s, colon + 1))?;
    let title = skip_gap(s, destination);
    let titled = if title > destination {
        title_end(s, title).and_then(|end| line_end(s, end))
    } else {
        None
    };
    // What looks like a title and is none is no part of the definition,
    // which then has to end before it.
    titled.or_else(|| line_end(s, destination))
}

/// The end, after its `)`, of the `(destination "title")` at `open` that
/// closes a link or an image, if its destination ends at `destination`.
pub(crate) fn closing_end(s: &str, open: usize, destination: usize) -> Option<usize> {
    if destination_end(s, skip_white(s, open + 1)) != Some(destination) {
        return None;
    }
    let title = skip_white(s, destination);
    let titled = if title > destination {
        title_end(s, title)
    } else {
        None
    };
    let close = skip_white(s, titled.unwrap_or(title));
    (s.as_bytes().get(close) == Some(&b')')).then_some(close + 1)
}

/// The end of the label, brackets included, that `s` starts with.
fn label_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'[') {
        return None;
    }
    let mut at = 1;
    while at <= LONGEST_LABEL + 1 {
        match bytes.get(at)? {
            b']' => {
                let blank = bytes[1..at].iter().all(|&b| is_space(b));
                return (!blank).then_some(at + 1);
            }
            b'[' => return None,
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 2,
            _ => at += 1,
        }
    }
    None
}

/// The end of the destination at `start`, which is empty only before a `)`.
fn destination_end(s: &str, start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut at = start;
    if bytes.get(at) == Some(&b'<') {
        at += 1;
        loop {
            match bytes.get(at)? {
                // comrak takes one at the very end of the text for open.
                b'>' => return (at + 1 < bytes.len()).then_some(at + 1),
                b'\n' | b'\r' | b'<' => return None,
                b'\\' => at += 2,
                _ => at += 1,
            }
        }
    }
    let mut open = 0;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 1,
            b'(' if open == DEEPEST_PARENTHESES => return None,
            b'(' => open += 1,
            b')' if open == 0 => break,
            b')' => open -= 1,
            b' ' => break,
            _ if byte.is_ascii_control() => break,
            _ => {}
        }
        at += 1;
    }
    (open == 0 && (at > start || bytes.get(at) == Some(&b')'))).then_some(at)
}

/// The end of the title, quotes included, at `start`.
///
/// It is the longest one, as comrak finds it: a backslash before a quote is
/// an escape when a quote comes later, and otherwise a character.
fn title_end(s: &str, start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let close = match bytes.get(start)? {
        b'(' => b')',
        &quote @ (b'"' | b'\'') => quote,
        _ => return None,
    };
    let mut escaped = None;
    for at in start + 1..bytes.len() {
        let byte = bytes[at];
        let is_escaped = at > start + 1 && bytes[at - 1] == b'\\';
        if byte == close {
            if !is_escaped {
                return Some(at + 1);
            }
            escaped = Some(at + 1);
        } else if byte == b'(' && close == b')' && !is_escaped {
            break;
        }
    }
    escaped
}

/// Past spaces, at most one line ending, and spaces.
fn skip_gap(s: &str, at: usize) -> usize {
    match line_end(s, at) {
        Some(next) => skip_spaces(s, next),
        None => skip_spaces(s, at),
    }
}

/// Past the line ending at `at`, with spaces before it, or the end of the
/// text.
fn line_end(s: &str, at: usize) -> Option<usize> {
    let at = skip_spaces(s, at);
    let rest = s.as_bytes().get(at..)?;
    if rest.starts_with(b"\r\n") {
        Some(at + 2)
    } else if rest.is_empty() {
        Some(at)
    } else {
        matches!(rest[0], b'\r' | b'\n').then_some(at + 1)
    }
}

/// Past spaces and tabs.
pub(crate) fn skip_spaces(s: &str, at: usize) -> usize {
    let spaces = s.bytes().skip(at);
    at + spaces.take_while(|b| matches!(b, b' ' | b'\t')).count()
}

/// Past white space and line endings.
fn skip_white(s: &str, at: usize) -> usize {
    let white = |b: &u8| is_space(*b) || matches!(b, b'\x0b' | b'\x0c');
    at + s.bytes().skip(at).take_while(white).count()
}

/// What comrak takes for white space round a label.
fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

/// The number of lines in `s`; the last may have no ending.
fn line_count(s: &str) -> usize {
    let bytes = s.as_bytes();
    let endings = (0..bytes.len())
        .filter(|&i| bytes[i] == b'\n' || bytes[i] == b'\r' && bytes.get(i + 1) != Some(&b'\n'))
        .count();
    endings + usize::from(!s.is_empty() && !s.ends_with(['\r', '\n']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use comrak::Arena;
    use comrak::nodes::NodeValue;
    use proptest::prelude::*;

    #[test]
    fn definitions_of_one_line() {
        assert_eq!(definition_lines("[a]: /a\nb\n"), 1);
        assert_eq!(definition_lines("[a]: /a\n[b]: <b c>  \r\nd\n"), 2);
        assert_eq!(definition_lines("[a]: /a"), 1);
        assert_eq!(definition_lines("[a] b\n"), 0);
        assert_eq!(definition_lines("[a]: /a b\n"), 0);
        assert_eq!(definition_lines("[ ]: /a\n"), 0);
        assert_eq!(definition_lines("[a]: /a\n [b]: /b\n"), 1);
    }

    #[test]
    fn definitions_of_more_lines() {
        assert_eq!(definition_lines("[a\nb]:\n/a\n'c\nd'\ne\n"), 5);
        // The title is none: the definition ends before it.
        assert_eq!(definition_lines("[a]: /a\n\"b\" c\n"), 1);
        assert_eq!(definition_lines("[a]: /a\n\"b\n[c]: /c\n"), 1);
        assert_eq!(definition_lines("[a]: /a\r(b\r)\rc"), 3);
    }

    #[test]
    fn a_label_has_a_longest_length() {
        let definition = |len| format!("[{}]: /a\n", "x".repeat(len));
        assert_eq!(definition_lines(&definition(1000)), 1);
        assert_eq!(definition_lines(&definition(1001)), 0);
    }

    /// The kinds of the blocks of `md`, and the inline nodes of the first.
    /// What follows it is there as comrak only fills in as much text by
    /// references as the document is long.
    fn first_block(md: &str) -> (Vec<&'static str>, String) {
        let arena = Arena::new();
        let long = format!("{md}\n\n{}", "x".repeat(1000));
        let root = comrak::parse_document(&arena, &long, &crate::options());
        let mut kinds: Vec<_> = root
            .children()
            .map(|b| b.data().value.xml_node_name())
            .collect();
        kinds.pop();
        let mut text = String::new();
        for node in root.first_child().iter().flat_map(|b| b.descendants()) {
            text.push_str(&match &node.data().value {
                // comrak gives it the title that turned out to be none.
                NodeValue::Link(link) => format!("link {} ", link.url),
                other => format!("{other:?} "),
            });
        }
        (kinds, text)
    }

    /// Pieces that make definitions and what is nearly one.
    const PIECES: &[&str] = &[
        "[a]: /a\n",
        "[b]: /b\n",
        "[a]:",
        "[a\\]]: ",
        "[",
        "]",
        ":",
        "/a",
        "<b c>",
        "<",
        ">",
        "\"t\"",
        "'t'",
        "(t)",
        "\"",
        "'",
        "(",
        ")",
        "\\",
        " ",
        "\t",
        "\n",
        "\n",
        "\r\n",
        "\r",
        "\n\"",
        "\n(",
        "é",
        "x",
        "\u{c}",
        "\u{1}",
    ];

    /// `s` with no blank line, which would end the paragraph, and no line
    /// that starts another block or is indented.
    fn one_paragraph(s: &str) -> String {
        let mut out = String::new();
        for line in s.split_inclusive(['\n', '\r']) {
            let line = line.trim_start_matches([' ', '\t', '>']);
            if !line.trim().is_empty() {
                out.push_str(line);
            }
        }
        out
    }

    #[test]
    fn a_link_closes_after_its_destination_and_title() {
        fn end<'s>(s: &'s str, destination: &str) -> Option<&'s str> {
            let to = s.find(destination).unwrap() + destination.len();
            closing_end(s, 0, to).map(|end| &s[..end])
        }
        assert_eq!(end("(u\n) b)", "u"), Some("(u\n)"));
        assert_eq!(end("(\n)", "\n"), Some("(\n)"));
        assert_eq!(
            end("(\r\n<v>\x0b\n'\n)' )", "<v>"),
            Some("(\r\n<v>\x0b\n'\n)' )")
        );
        assert_eq!(end("(u\n\"t\\\")\")", "u"), Some("(u\n\"t\\\")\")"));
        // The destination ends elsewhere, or no `)` follows.
        assert_eq!(end("(u(1)\n)", "u"), None);
        assert_eq!(end("(u\n\"t\" x)", "u"), None);
        assert_eq!(end("(u\n(t)", "u"), None);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]

        /// What follows a link in comrak follows it here.
        #[test]
        fn a_link_closes_where_comrak_closes_it(
            pieces in prop::collection::vec(prop::sample::select(PIECES), 0..10),
        ) {
            let link = one_paragraph(&format!("[a]({})", pieces.concat()));
            let md = format!("{link}.\n\n[a]: /a\n");
            let arena = Arena::new();
            let root = comrak::parse_document(&arena, &md, &crate::options());
            // `[a](` can be cut off by a block that the next line starts.
            let first = root.first_child().and_then(|block| block.first_child());
            let link = first.filter(|node| matches!(node.data().value, NodeValue::Link(_)));
            if let Some(link) = link {
                // Nothing before its end is counted as a line.
                let to = link.data().sourcepos.end.column;
                let end = closing_end(&md, "[a]".len(), to).unwrap_or(to);
                prop_assert!(md[..end].ends_with([')', ']']), "{:?} of {:?}", &md[..end], md);
                let next = link.next_sibling().expect("a full stop").data().sourcepos.start;
                // comrak leaves out blanks before a line ending, and a
                // backslash.
                let between = &md[end..next.column - 1];
                prop_assert!(between.trim_matches([' ', '\t']).len() <= 1, "{:?} in {:?}", between, md);
                prop_assert!(!between.contains(')'), "{:?} in {:?}", between, md);
            }
        }

        /// comrak keeps the definitions as text in a paragraph right above
        /// a table: so it shows the lines left, whatever they look like.
        #[test]
        fn the_lines_left_are_the_ones_comrak_leaves(
            pieces in prop::collection::vec(prop::sample::select(PIECES), 0..14),
        ) {
            let md = one_paragraph(&format!("[a]: /a\n{}\nx\n", pieces.concat()));
            let (taken, left) = md.split_at(definitions_end(&md));
            prop_assert_eq!(first_block(taken).0.len(), 0, "taken {:?} of {:?}", taken, md);
            let (blocks, text) = first_block(&md);
            let (kept, kept_text) = first_block(&format!("{taken}\n\n{left}h\n|-|\n"));
            // A line can start a block of HTML, more so without one above.
            if blocks == ["paragraph"] && !left.starts_with('<') {
                prop_assert_eq!(kept, ["paragraph", "table"], "left {:?} of {:?}", left, md);
                prop_assert_eq!(text, kept_text, "left {:?} of {:?}", left, md);
            }
        }
    }
}
