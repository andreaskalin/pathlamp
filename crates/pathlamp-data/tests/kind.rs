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
