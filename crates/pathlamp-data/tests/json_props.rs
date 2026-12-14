mod common;

use common::{all_rows, lines, row_text};
use pathlamp_data::{Kind, plan};
use proptest::prelude::*;
use serde_json::Value;

fn text_strategy() -> impl Strategy<Value = String> {
    "[ -~é\u{1f600}\n\t\"\\\\]{0,8}"
}

fn value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        // Small, so that one inserted `e` never makes an exponent that
        // serde_json rejects as out of range (we accept any exponent).
        (-999i64..1000).prop_map(Value::from),
        (-1000i32..1000).prop_map(|n| Value::from(f64::from(n) / 8.0)),
        text_strategy().prop_map(Value::String),
    ];
    leaf.prop_recursive(4, 40, 5, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
            prop::collection::vec((text_strategy(), inner), 0..5)
                .prop_map(|kv| Value::Object(kv.into_iter().collect())),
        ]
    })
}

const SPACES: &[&str] = &["", "", " ", "\n", "\r\n", "\t", "\r", "  \n  ", "\n\n"];

/// `compact` with white space put around every structural character.
fn spaced(compact: &str, picks: &[usize]) -> String {
    let mut out = String::new();
    let mut in_string = false;
    let mut escaped = false;
    let mut n = 0;
    let mut space = |out: &mut String| {
        out.push_str(SPACES[picks[n % picks.len()] % SPACES.len()]);
        n += 1;
    };
    space(&mut out);
    for c in compact.chars() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if matches!(c, '{' | '}' | '[' | ']' | ',' | ':') {
            space(&mut out);
            out.push(c);
            space(&mut out);
        } else {
            if c == '"' {
                in_string = true;
            }
            out.push(c);
        }
    }
    space(&mut out);
    out
}

fn texts(v: &Value, picks: &[usize]) -> Vec<String> {
    let compact = serde_json::to_string(v).unwrap();
    let pretty = serde_json::to_string_pretty(v).unwrap();
    let spaced_text = spaced(&compact, picks);
    vec![compact, pretty, spaced_text]
}

fn picks() -> impl Strategy<Value = Vec<usize>> {
    prop::collection::vec(0usize..100, 1..16)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn plan_accepts_every_generated_value(v in value(), p in picks()) {
        for text in texts(&v, &p) {
            prop_assert!(plan(&text, Kind::Json).is_ok(), "{text:?}");
        }
    }

    #[test]
    fn plan_agrees_with_serde_json_on_a_mutated_text(
        v in value(),
        p in picks(),
        at in any::<prop::sample::Index>(),
        insert in prop::option::of(prop::sample::select(
            "{}[],:\"\\ 0123456789-+.eEtrufalsnxé\n".chars().collect::<Vec<_>>(),
        )),
    ) {
        for text in texts(&v, &p) {
            let mut chars: Vec<char> = text.chars().collect();
            let i = at.index(chars.len() + 1);
            match insert {
                Some(c) => chars.insert(i, c),
                None if i < chars.len() => {
                    chars.remove(i);
                }
                None => {}
            }
            let mutated: String = chars.into_iter().collect();
            let ours = plan(&mutated, Kind::Json);
            let theirs = serde_json::from_str::<Value>(&mutated);
            prop_assert_eq!(ours.is_ok(), theirs.is_ok(), "{:?}", mutated);
            if let Err(e) = ours {
                prop_assert!(e.offset <= mutated.len());
                prop_assert!(mutated.is_char_boundary(e.offset));
            }
        }
    }

    #[test]
    fn the_rows_joined_parse_to_the_same_value(v in value(), p in picks()) {
        for text in texts(&v, &p) {
            let plan = plan(&text, Kind::Json).unwrap();
            let rows: Vec<String> = all_rows(&plan, &text)
                .iter()
                .flat_map(|(_, rows)| rows.iter())
                .map(|row| row_text(&text, row))
                .collect();
            let joined = rows.join("\n");
            let back: Value = serde_json::from_str(&joined).map_err(|e| {
                TestCaseError::fail(format!("{e}: {joined:?} from {text:?}"))
            })?;
            prop_assert_eq!(&back, &v);
        }
    }

    #[test]
    fn every_byte_but_white_space_between_tokens_is_in_one_piece_in_order(
        v in value(),
        p in picks(),
    ) {
        for text in texts(&v, &p) {
            let plan = plan(&text, Kind::Json).unwrap();
            let mut covered = vec![false; text.len()];
            let mut last_end = 0;
            for (line, rows) in all_rows(&plan, &text) {
                let range = lines(&text)[line - 1].clone();
                prop_assert!(!rows.is_empty());
                for row in rows {
                    for piece in row.pieces {
                        prop_assert!(piece.range.start >= last_end, "order in {text:?}");
                        prop_assert!(piece.range.start < piece.range.end);
                        prop_assert!(
                            range.start <= piece.range.start && piece.range.end <= range.end,
                            "a row holds bytes of another line in {text:?}"
                        );
                        last_end = piece.range.end;
                        for b in piece.range {
                            prop_assert!(!covered[b]);
                            covered[b] = true;
                        }
                    }
                }
            }
            for (i, b) in text.bytes().enumerate() {
                if !covered[i] {
                    prop_assert!(
                        matches!(b, b' ' | b'\t' | b'\n' | b'\r'),
                        "byte {i} of {text:?} is in no piece"
                    );
                }
            }
        }
    }

    #[test]
    fn row_count_equals_the_rows_of_every_line(v in value(), p in picks()) {
        for text in texts(&v, &p) {
            let plan = plan(&text, Kind::Json).unwrap();
            for (i, range) in lines(&text).into_iter().enumerate() {
                prop_assert_eq!(
                    plan.row_count(&text, i + 1, range.clone()),
                    plan.rows(&text, i + 1, range).len()
                );
            }
        }
    }

    #[test]
    fn json_lines_never_fail_and_a_row_never_spans_two_lines(
        text in "[ -~\n]{0,60}",
    ) {
        let plan = plan(&text, Kind::JsonLines).unwrap();
        for (line, range) in lines(&text).into_iter().enumerate() {
            let rows = plan.rows(&text, line + 1, range.clone());
            prop_assert!(!rows.is_empty());
            prop_assert_eq!(plan.row_count(&text, line + 1, range.clone()), rows.len());
            for row in rows {
                for piece in row.pieces {
                    prop_assert!(range.start <= piece.range.start && piece.range.end <= range.end);
                }
            }
        }
    }
}
