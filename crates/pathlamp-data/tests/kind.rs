use pathlamp_data::Kind;

#[test]
fn the_language_json_is_json() {
    assert_eq!(Kind::of("a.txt", Some("json"), ""), Some(Kind::Json));
    assert_eq!(Kind::of("a.json", Some("json"), ""), Some(Kind::Json));
    assert_eq!(Kind::of("", Some("JSON"), "x"), Some(Kind::Json));
}

#[test]
fn jsonl_and_ndjson_are_json_lines_whatever_the_language() {
    assert_eq!(Kind::of("log.jsonl", None, ""), Some(Kind::JsonLines));
    assert_eq!(Kind::of("dir/log.ndjson", None, ""), Some(Kind::JsonLines));
    assert_eq!(Kind::of("LOG.NDJSON", None, ""), Some(Kind::JsonLines));
    assert_eq!(
        Kind::of("log.jsonl", Some("json"), "{}"),
        Some(Kind::JsonLines)
    );
}

#[test]
fn the_extension_json_is_json_when_no_language_is_known() {
    assert_eq!(Kind::of("a.json", None, "not json"), Some(Kind::Json));
}

#[test]
fn another_language_is_not_data() {
    assert_eq!(Kind::of("a.rs", Some("rust"), "{}"), None);
    assert_eq!(Kind::of("a.md", Some("markdown"), "[1]"), None);
}

#[test]
fn with_no_language_the_first_character_that_is_not_white_space_decides() {
    assert_eq!(Kind::of("x", None, "{\"a\":1}"), Some(Kind::Json));
    assert_eq!(Kind::of("x", None, " \n\t[1]"), Some(Kind::Json));
    assert_eq!(Kind::of("x.txt", None, "\r\n  {"), Some(Kind::Json));
    assert_eq!(Kind::of("x", None, "hello"), None);
    assert_eq!(Kind::of("x", None, "   \n"), None);
    assert_eq!(Kind::of("x", None, ""), None);
}

// ---------------------------------------------------------------------
// XML (code 6, format-xml-layout).
// ---------------------------------------------------------------------

#[test]
fn the_language_xml_is_xml() {
    assert_eq!(Kind::of("a.xml", Some("xml"), "<a/>"), Some(Kind::Xml));
    assert_eq!(Kind::of("a.txt", Some("xml"), ""), Some(Kind::Xml));
    assert_eq!(Kind::of("", Some("XML"), "x"), Some(Kind::Xml));
}

#[test]
fn the_listed_extensions_are_xml_when_no_language_is_known() {
    for path in [
        "icon.svg",
        "schema.xsd",
        "style.xsl",
        "style.xslt",
        "Info.plist",
        "feed.rss",
        "feed.atom",
        "dir/ICON.SVG",
    ] {
        assert_eq!(Kind::of(path, None, "not xml"), Some(Kind::Xml), "{path}");
    }
}

#[test]
fn with_no_language_a_first_angle_bracket_is_xml() {
    assert_eq!(Kind::of("x", None, "<a/>"), Some(Kind::Xml));
    assert_eq!(
        Kind::of("x", None, " \n\t<?xml version=\"1.0\"?>"),
        Some(Kind::Xml)
    );
    assert_eq!(Kind::of("x.txt", None, "\r\n  <root>"), Some(Kind::Xml));
}

#[test]
fn an_html_file_is_not_data() {
    assert_eq!(Kind::of("page.html", Some("html"), "<html></html>"), None);
    assert_eq!(Kind::of("page.html", None, "<html></html>"), None);
    assert_eq!(Kind::of("dir/PAGE.HTML", None, "<p>x</p>"), None);
}

// ---------------------------------------------------------------------
// JSON Lines by content (code 6, format-jsonl).
// ---------------------------------------------------------------------

#[test]
fn with_no_language_two_values_on_two_lines_are_json_lines() {
    assert_eq!(
        Kind::of("x", None, "{\"a\":1}\n{\"b\":2}\n"),
        Some(Kind::JsonLines)
    );
    assert_eq!(
        Kind::of("x", None, "{\"a\":1}\n\n[1,2]\r\n{}"),
        Some(Kind::JsonLines)
    );
}

#[test]
fn a_file_of_which_a_line_is_not_json_is_not_json_lines() {
    assert_eq!(
        Kind::of("x.txt", None, "{\"a\":1}\nprose\n"),
        Some(Kind::Json)
    );
    assert_eq!(
        Kind::of("x.txt", None, "{ prose\nmore prose\n"),
        Some(Kind::Json)
    );
}

#[test]
fn one_value_over_several_lines_stays_json() {
    assert_eq!(Kind::of("x", None, "{\n  \"a\": 1\n}\n"), Some(Kind::Json));
    assert_eq!(Kind::of("x", None, "[1,\n2]\n"), Some(Kind::Json));
}

#[test]
fn a_named_json_file_with_two_values_stays_json() {
    assert_eq!(Kind::of("a.json", None, "{}\n{}\n"), Some(Kind::Json));
    assert_eq!(Kind::of("a", Some("json"), "{}\n{}\n"), Some(Kind::Json));
}

// ---------------------------------------------------------------------
// By name alone (code 6, format-xml-claimed).
// ---------------------------------------------------------------------

#[test]
fn a_file_claims_its_kind_by_extension_or_language_alone() {
    assert_eq!(Kind::claimed("a.json", None), Some(Kind::Json));
    assert_eq!(Kind::claimed("dir/log.NDJSON", None), Some(Kind::JsonLines));
    assert_eq!(
        Kind::claimed("a.jsonl", Some("json")),
        Some(Kind::JsonLines)
    );
    assert_eq!(Kind::claimed("icon.SVG", None), Some(Kind::Xml));
    assert_eq!(Kind::claimed("Info.plist", None), Some(Kind::Xml));
    assert_eq!(Kind::claimed("feed.atom", None), Some(Kind::Xml));
    assert_eq!(Kind::claimed("a.txt", Some("xml")), Some(Kind::Xml));
    assert_eq!(Kind::claimed("a.txt", Some("json")), Some(Kind::Json));
    assert_eq!(Kind::claimed("page.html", None), None);
    assert_eq!(Kind::claimed("notes", None), None);
    assert_eq!(Kind::claimed("a.rs", Some("rust")), None);
}

#[test]
fn only_the_first_line_may_start_with_a_byte_order_mark_in_json_lines() {
    assert_eq!(
        Kind::of("x", None, "\u{feff}{\"a\":1}\n{\"b\":2}\n"),
        Some(Kind::JsonLines)
    );
    assert_eq!(
        Kind::of("x", None, "{\"a\":1}\n\u{feff}{\"b\":2}\n"),
        Some(Kind::Json)
    );
}
