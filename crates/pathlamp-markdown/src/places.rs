//! Finds many texts in one line at once.
//!
//! A text span is placed by its content when comrak's position does not
//! hold it (see `anchor_literal` in [`crate::inlines`]). Searching the line
//! for each such span would cost the square of the line's length, so the
//! texts of all spans to come are looked for in one walk over the line,
//! with an Aho-Corasick automaton.

use std::collections::HashMap;

/// Where a text is found, by the byte it starts at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Places {
    /// The last place before the wanted one.
    pub(crate) before: Option<usize>,
    /// The first place at or after the wanted one.
    pub(crate) after: Option<usize>,
    /// The last place of all.
    pub(crate) last: Option<usize>,
}

/// The places in `line` of each text of `wanted`, a text that is not empty
/// with the place it is wanted at. Places may overlap.
///
/// Costs the length of the line and the texts, and one step for every
/// place of every different text (few texts can share a place: they are
/// each other's ends).
pub(crate) fn places(line: &str, wanted: &[(String, usize)]) -> Vec<Places> {
    let (trie, mut texts) = automaton(wanted);
    let mut found = vec![Places::default(); wanted.len()];
    let mut state = ROOT;
    for (i, &byte) in line.as_bytes().iter().enumerate() {
        state = trie.step(state, byte);
        let mut end = Some(state);
        while let Some(node) = end {
            if let Some(text) = trie.nodes[node].text {
                let text = &mut texts[text];
                let at = i + 1 - text.len;
                while let Some(&w) = text.wanted.get(text.passed)
                    && wanted[w].1 <= at
                {
                    found[w].before = text.last;
                    found[w].after = Some(at);
                    text.passed += 1;
                }
                text.last = Some(at);
            }
            end = trie.nodes[node].shorter;
        }
    }
    for text in texts {
        for (i, w) in text.wanted.into_iter().enumerate() {
            found[w].last = text.last;
            if i >= text.passed {
                found[w].before = text.last;
            }
        }
    }
    found
}

/// One of the different texts looked for.
struct Text {
    len: usize,
    /// The indexes in `wanted` it has, by the place it is wanted at.
    wanted: Vec<usize>,
    /// How many of them the walk has passed.
    passed: usize,
    /// The last place found.
    last: Option<usize>,
}

const ROOT: usize = 0;

/// A node of the trie: the start of one or more texts.
#[derive(Clone, Copy, Default)]
struct Node {
    /// The node of its longest proper suffix that is in the trie.
    suffix: usize,
    /// The node of its longest proper suffix that is a whole text.
    shorter: Option<usize>,
    /// The text that ends here, by its index in the different texts.
    text: Option<usize>,
}

struct Trie {
    nodes: Vec<Node>,
    next: HashMap<(usize, u8), usize>,
}

impl Trie {
    /// The node of the longest suffix of `node` and `byte` in the trie.
    fn step(&self, mut node: usize, byte: u8) -> usize {
        loop {
            if let Some(&next) = self.next.get(&(node, byte)) {
                return next;
            }
            if node == ROOT {
                return ROOT;
            }
            node = self.nodes[node].suffix;
        }
    }
}

/// The trie of the texts of `wanted`, and the different texts.
fn automaton(wanted: &[(String, usize)]) -> (Trie, Vec<Text>) {
    let mut trie = Trie {
        nodes: vec![Node::default()],
        next: HashMap::new(),
    };
    let mut texts: Vec<Text> = Vec::new();
    for (w, (text, _)) in wanted.iter().enumerate() {
        let mut node = ROOT;
        for byte in text.bytes() {
            node = *trie.next.entry((node, byte)).or_insert_with(|| {
                trie.nodes.push(Node::default());
                trie.nodes.len() - 1
            });
        }
        let index = *trie.nodes[node].text.get_or_insert_with(|| {
            texts.push(Text {
                len: text.len(),
                wanted: Vec::new(),
                passed: 0,
                last: None,
            });
            texts.len() - 1
        });
        texts[index].wanted.push(w);
    }
    for text in &mut texts {
        text.wanted.sort_by_key(|&w| wanted[w].1);
    }
    // Suffixes are shorter, so the nodes are linked by their depth: one
    // byte further into every text at a time.
    let mut open: Vec<(usize, std::str::Bytes<'_>)> = texts
        .iter()
        .map(|text| (ROOT, wanted[text.wanted[0]].0.bytes()))
        .collect();
    while !open.is_empty() {
        open.retain_mut(|(node, bytes)| {
            let Some(byte) = bytes.next() else {
                return false;
            };
            let parent = *node;
            *node = trie.next[&(parent, byte)];
            if parent != ROOT {
                let suffix = trie.step(trie.nodes[parent].suffix, byte);
                let Node { shorter, text, .. } = trie.nodes[suffix];
                trie.nodes[*node].suffix = suffix;
                trie.nodes[*node].shorter = text.map_or(shorter, |_| Some(suffix));
            }
            true
        });
    }
    (trie, texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The same by searching the line for each text.
    fn one_by_one(line: &str, wanted: &[(String, usize)]) -> Vec<Places> {
        wanted
            .iter()
            .map(|(text, near)| {
                let all = || {
                    line.char_indices()
                        .map(|(at, _)| at)
                        .filter(|&at| line[at..].starts_with(text.as_str()))
                };
                Places {
                    before: all().rfind(|at| at < near),
                    after: all().find(|at| at >= near),
                    last: all().next_back(),
                }
            })
            .collect()
    }

    #[test]
    fn a_text_is_found_on_both_sides_of_the_place_it_is_wanted_at() {
        let found = places("ab ab ab", &[("ab".to_string(), 4)]);
        let expected = Places {
            before: Some(3),
            after: Some(6),
            last: Some(6),
        };
        assert_eq!(found, [expected]);
    }

    proptest! {
        #[test]
        fn many_texts_are_found_as_one_by_one(
            line in "[ab日]{0,40}",
            wanted in prop::collection::vec(("[ab日]{1,5}", 0usize..100), 0..12),
        ) {
            prop_assert_eq!(places(&line, &wanted), one_by_one(&line, &wanted));
        }
    }
}
