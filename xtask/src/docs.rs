//! `xtask docs`: writes `docs/commands.md` and `docs/keys.md` from the
//! built binary, or with `--check` fails when a committed file differs.
//!
//! Stub: the red commit.

use std::path::PathBuf;

use serde_json::Value;

use crate::Options;

/// A generated file: its path below the repository root and its text.
pub type Generated = (PathBuf, String);

/// `docs/commands.md` from the `rpc.discover` document.
pub fn render_commands(_discovery: &Value) -> String {
    String::new()
}

/// `docs/keys.md` from the key sheets: for each profile, its contexts
/// with the markdown `keys.effective` returned for each.
pub fn render_keys(_sheets: &[(String, Vec<(String, String)>)]) -> String {
    String::new()
}

/// Runs `bin` with an empty configuration and renders both files.
pub fn generate(_bin: &std::path::Path) -> Result<Vec<Generated>, String> {
    Err("not written yet".into())
}

pub fn run(_options: &Options, _check: bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Value {
        json!({
            "api_version": "9.8.7",
            "methods": [
                {
                    "name": "view.scroll",
                    "description": "Scrolls the view.",
                    "layer": "session",
                    "x-layer": "session",
                    "x-stability": "stable",
                    "params": [
                        {"name": "unit", "required": true, "schema": {
                            "$defs": {"Unit": {"oneOf": [
                                {"const": "line", "type": "string"},
                                {"const": "page", "type": "string"}]}},
                            "$ref": "#/$defs/Unit",
                            "description": "How far."}},
                        {"name": "count", "required": false, "schema": {
                            "default": 1, "description": "How many.",
                            "format": "int64", "type": ["integer", "null"]}}
                    ],
                    "result": {"name": "result", "schema": {
                        "properties": {"top": {"type": "integer"}, "line": {"type": "integer"}},
                        "type": "object"}}
                },
                {
                    "name": "bookmark.set",
                    "description": "Sets a bookmark.",
                    "x-layer": "core",
                    "x-stability": "unstable",
                    "params": [{"name": "tags", "required": false, "schema": {
                        "type": "array", "items": {"type": "string"}, "description": "Tags."}}],
                    "result": {"name": "result", "schema": {"type": "object"}}
                }
            ]
        })
    }

    #[test]
    fn the_commands_file_says_it_is_generated_and_gives_the_api_version() {
        let text = render_commands(&fixture());
        assert!(text.contains("cargo xtask docs"), "{text}");
        assert!(text.contains("`9.8.7`"), "{text}");
    }

    #[test]
    fn namespaces_come_in_alphabetical_order_with_their_commands() {
        let text = render_commands(&fixture());
        let bookmark = text.find("## bookmark").expect("bookmark section");
        let view = text.find("## view").expect("view section");
        assert!(bookmark < view, "{text}");
        let set = text.find("`bookmark.set`").unwrap();
        assert!(bookmark < set && set < view, "{text}");
    }

    #[test]
    fn an_entry_shows_layer_stability_and_description() {
        let text = render_commands(&fixture());
        assert!(text.contains("Layer: session"), "{text}");
        assert!(text.contains("Stability: stable"), "{text}");
        assert!(text.contains("Layer: core"), "{text}");
        assert!(text.contains("Stability: unstable"), "{text}");
        assert!(text.contains("Scrolls the view."), "{text}");
    }

    #[test]
    fn a_required_and_an_optional_parameter_are_told_apart() {
        let text = render_commands(&fixture());
        let unit = text.lines().find(|l| l.starts_with("| `unit`")).unwrap();
        let count = text.lines().find(|l| l.starts_with("| `count`")).unwrap();
        assert!(unit.contains("| yes |"), "{unit}");
        assert!(count.contains("| no |"), "{count}");
        assert!(count.contains("integer"), "{count}");
        assert!(!count.contains("null"), "{count}");
        assert!(count.contains("| `1` |"), "default shown: {count}");
    }

    #[test]
    fn an_enum_lists_its_values() {
        let text = render_commands(&fixture());
        let unit = text.lines().find(|l| l.starts_with("| `unit`")).unwrap();
        assert!(unit.contains("`line`") && unit.contains("`page`"), "{unit}");
    }

    #[test]
    fn an_array_parameter_says_what_it_holds() {
        let text = render_commands(&fixture());
        let tags = text.lines().find(|l| l.starts_with("| `tags`")).unwrap();
        assert!(tags.contains("array of string"), "{tags}");
    }

    #[test]
    fn the_result_is_one_line() {
        let text = render_commands(&fixture());
        assert!(text.contains("Result: object {top, line}"), "{text}");
        assert!(text.contains("Result: object\n"), "{text}");
    }

    #[test]
    fn the_keys_file_has_a_section_per_profile_and_a_table_per_context() {
        let table =
            "| Keys | Command | Origin |\n| --- | --- | --- |\n| `j` | `view.scroll` | base |\n";
        let sheets = vec![
            (
                "vi".to_string(),
                vec![
                    ("document".to_string(), format!("## document\n\n{table}")),
                    (
                        "toc".to_string(),
                        "## toc\n\n| Keys | Command | Origin |\n| --- | --- | --- |\n".to_string(),
                    ),
                ],
            ),
            (
                "less".to_string(),
                vec![("document".to_string(), format!("## document\n\n{table}"))],
            ),
        ];
        let text = render_keys(&sheets);
        assert!(text.contains("cargo xtask docs"), "{text}");
        assert!(text.contains("## vi"), "{text}");
        assert!(text.contains("## less"), "{text}");
        assert!(text.contains("### document"), "{text}");
        assert!(text.contains(table), "{text}");
        assert!(
            !text.contains("### toc"),
            "an empty table is left out: {text}"
        );
    }
}
