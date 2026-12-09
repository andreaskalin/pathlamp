//! The nearest known name to an unknown one, for "did you mean".
//!
//! Pure, and computed from the names the caller knows only: the text
//! that held the unknown name is never looked at.

/// The one of `known` that `name` most likely meant, or `None`.
///
/// A name is close when it is at most two edits away (an insert, a
/// delete, a replace, or a swap of two neighbours), or a third of
/// `name`'s length if that is less. Failing that, a known name that
/// ends in the same last segment as `name` (the part after the last
/// `.`) is meant: `line_numbers` for `view.line_numbers`. The closest
/// is returned; when two different names are equally close, or none is
/// close, there is no suggestion.
pub fn did_you_mean<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let known: Vec<&str> = known.into_iter().collect();
    let chars: Vec<char> = name.chars().collect();
    let limit = (chars.len() / 3).min(2);
    let mut by_distance: Vec<(usize, &str)> = known
        .iter()
        .map(|k| (distance(&chars, &k.chars().collect::<Vec<_>>()), *k))
        .filter(|(d, _)| *d <= limit)
        .collect();
    if by_distance.is_empty() {
        let last = last_segment(name);
        by_distance = known
            .iter()
            .filter(|k| !last.is_empty() && last_segment(k) == last)
            .map(|k| (0, *k))
            .collect();
    }
    let best = by_distance.iter().map(|(d, _)| *d).min()?;
    let mut closest = by_distance.iter().filter(|(d, _)| *d == best);
    let (_, first) = closest.next()?;
    closest.all(|(_, other)| other == first).then_some(*first)
}

fn last_segment(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The edit distance of `a` and `b`, counting a swap of two neighbours
/// as one edit (optimal string alignment).
fn distance(a: &[char], b: &[char]) -> usize {
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}
