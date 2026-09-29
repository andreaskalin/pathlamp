//! THIRD-PARTY.md completeness: every non-workspace package in
//! `cargo metadata` must be listed, and nothing else may be.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Checks `THIRD-PARTY.md` against the packages Cargo resolved for `root`.
/// `Err` carries a human-readable list of the discrepancies.
pub fn check_third_party(root: &Path) -> Result<(), String> {
    let metadata = cargo_metadata(root)?;
    let actual = external_packages(&metadata)?;
    let text = std::fs::read_to_string(root.join("THIRD-PARTY.md"))
        .map_err(|e| format!("cannot read THIRD-PARTY.md: {e}"))?;
    let listed = listed_crates(&text);
    let mut problems = Vec::new();
    for name in actual.difference(&listed) {
        problems.push(format!(
            "`{name}` is a dependency but missing from THIRD-PARTY.md"
        ));
    }
    for name in listed.difference(&actual) {
        problems.push(format!(
            "`{name}` is listed in THIRD-PARTY.md but is not a dependency"
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

fn cargo_metadata(root: &Path) -> Result<String, String> {
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--locked"])
        .output()
        .map_err(|e| format!("cannot run cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}

/// Names of all resolved packages that are not workspace members.
fn external_packages(metadata: &str) -> Result<BTreeSet<String>, String> {
    let root = Json::parse(metadata)?;
    let members: BTreeSet<&str> = root
        .get("workspace_members")
        .and_then(Json::as_array)
        .ok_or("metadata has no workspace_members")?
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let packages = root
        .get("packages")
        .and_then(Json::as_array)
        .ok_or("metadata has no packages")?;
    let mut names = BTreeSet::new();
    for package in packages {
        let id = package
            .get("id")
            .and_then(Json::as_str)
            .ok_or("package without id")?;
        let name = package
            .get("name")
            .and_then(Json::as_str)
            .ok_or("package without name")?;
        if !members.contains(id) {
            names.insert(name.to_string());
        }
    }
    Ok(names)
}

/// Crate names in the dependency table: rows before the "Ported code" heading.
fn listed_crates(markdown: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in markdown.lines() {
        if line.trim_start().starts_with('#') && line.to_lowercase().contains("ported code") {
            break;
        }
        let Some(row) = line.trim().strip_prefix('|') else {
            continue;
        };
        let cell = row
            .split('|')
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches('`')
            .trim();
        let is_header = cell.eq_ignore_ascii_case("crate");
        let is_separator = cell.chars().all(|c| matches!(c, '-' | ':' | ' '));
        if !cell.is_empty() && !is_header && !is_separator {
            names.insert(cell.to_string());
        }
    }
    names
}

/// A minimal JSON value: enough to read `cargo metadata`.
enum Json {
    Null,
    Bool,
    Number,
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn parse(text: &str) -> Result<Json, String> {
        let mut parser = Parser {
            bytes: text.as_bytes(),
            pos: 0,
        };
        let value = parser.value()?;
        parser.skip_ws();
        if parser.pos == parser.bytes.len() {
            Ok(value)
        } else {
            Err("trailing data after JSON value".into())
        }
    }

    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self
            .bytes
            .get(self.pos)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.pos += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> Result<(), String> {
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("expected `{}` at byte {}", byte as char, self.pos))
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(format!("bad literal at byte {}", self.pos))
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.bytes.get(self.pos) {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string().map(Json::Str),
            Some(b't') => self.literal("true", Json::Bool),
            Some(b'f') => self.literal("false", Json::Bool),
            Some(b'n') => self.literal("null", Json::Null),
            Some(b'-' | b'0'..=b'9') => {
                while self
                    .bytes
                    .get(self.pos)
                    .is_some_and(|b| matches!(b, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'))
                {
                    self.pos += 1;
                }
                Ok(Json::Number)
            }
            _ => Err(format!("unexpected input at byte {}", self.pos)),
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.eat(b'{')?;
        let mut fields = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.eat(b':')?;
            fields.push((key, self.value()?));
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(fields));
                }
                _ => return Err(format!("bad object at byte {}", self.pos)),
            }
        }
    }

    fn array(&mut self) -> Result<Json, String> {
        self.eat(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(format!("bad array at byte {}", self.pos)),
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.eat(b'"')?;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let byte = *self.bytes.get(self.pos).ok_or("unterminated string")?;
            self.pos += 1;
            match byte {
                b'"' => return String::from_utf8(out).map_err(|e| e.to_string()),
                b'\\' => {
                    let escape = *self.bytes.get(self.pos).ok_or("unterminated escape")?;
                    self.pos += 1;
                    let ch = match escape {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => self.unicode_escape()?,
                        other => other as char,
                    };
                    let mut buf = [0; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                other => out.push(other),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let digits = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or("short \\u escape")?;
        self.pos += 4;
        let text = std::str::from_utf8(digits).map_err(|e| e.to_string())?;
        u32::from_str_radix(text, 16).map_err(|e| e.to_string())
    }

    fn unicode_escape(&mut self) -> Result<char, String> {
        let first = self.hex4()?;
        let code =
            if (0xD800..0xDC00).contains(&first) && self.bytes[self.pos..].starts_with(b"\\u") {
                self.pos += 2;
                let second = self.hex4()?;
                0x10000 + ((first - 0xD800) << 10) + (second.wrapping_sub(0xDC00) & 0x3FF)
            } else {
                first
            };
        Ok(char::from_u32(code).unwrap_or('\u{FFFD}'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_json_with_escapes() {
        let json = Json::parse(r#" {"a": [1, -2.5e3, true, null, "x\"é😀"], "b": {}} "#).unwrap();
        let items = json.get("a").and_then(Json::as_array).unwrap();
        assert_eq!(items[4].as_str(), Some("x\"é😀"));
        assert!(json.get("b").is_some());
    }

    #[test]
    fn rejects_malformed_json() {
        assert!(Json::parse("{\"a\": ").is_err());
        assert!(Json::parse("[1] x").is_err());
    }

    #[test]
    fn lists_crate_names_from_table_rows_only_before_ported_code() {
        let md = "| Crate | Version | Licence |\n|---|:-:|---|\n| `serde` | 1 | MIT |\n\
                  | anyhow | 1 | MIT |\n\n## Ported code\n\n| markless | MIT |\n";
        let names: Vec<_> = listed_crates(md).into_iter().collect();
        assert_eq!(names, ["anyhow", "serde"]);
    }
}
