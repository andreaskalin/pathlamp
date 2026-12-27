//! Colours of TeX, and how they are written anew: a name, `#rrggbb`, or
//! names that are mixed.

use std::collections::BTreeMap;

use super::number;

/// The colour `value` of `model`, if it is one. `defined` are those of the
/// formula itself.
pub(super) fn read(
    model: Option<&str>,
    value: &str,
    defined: &BTreeMap<String, String>,
) -> Option<String> {
    match model {
        None | Some("named") => {}
        Some(model) => return numbers(model, value),
    }
    if let Some(defined) = defined.get(value) {
        return Some(defined.clone());
    }
    if let Some(digits) = value.strip_prefix('#') {
        let right = matches!(digits.len(), 3 | 6) && digits.bytes().all(|b| b.is_ascii_hexdigit());
        return right.then(|| value.to_owned());
    }
    let mut parts = value.split('!').enumerate();
    let right = parts.all(|(at, part)| {
        if at % 2 == 0 {
            is_name(part) && (value == part || !defined.contains_key(part))
        } else {
            number::read(part).is_some_and(|share| (0.0..=100.0).contains(&share))
        }
    });
    right.then(|| value.to_owned())
}

fn is_name(text: &str) -> bool {
    text.len() < 40
        && text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The colour that is `value` in numbers, in one of the models of xcolor.
pub(super) fn numbers(model: &str, value: &str) -> Option<String> {
    if model == "HTML" {
        let right = value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit());
        return right.then(|| format!("#{value}"));
    }
    let (count, most) = match model {
        "rgb" => (3, 1.0),
        "RGB" => (3, 255.0),
        "gray" => (1, 1.0),
        "cmyk" => (4, 1.0),
        _ => return None,
    };
    let parts: Option<Vec<f64>> = value
        .split(',')
        .map(|part| number::read(part).filter(|n| (0.0..=most).contains(n)))
        .collect();
    let parts = parts.filter(|parts| parts.len() == count)?;
    let part = |at: usize| match model {
        "gray" => parts[0],
        "cmyk" => 1.0 - (parts[at] + parts[3]).min(1.0),
        _ => parts[at] / most,
    };
    let [red, green, blue] = [0, 1, 2].map(|at| (part(at) * 255.0).round() as u8);
    Some(format!("#{red:02x}{green:02x}{blue:02x}"))
}
