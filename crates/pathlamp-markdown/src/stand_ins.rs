//! Characters that stand for others in what comrak reads, because it would
//! make something of these that they are not. Each is as long as what it
//! stands for, so that every place stays what it is, and what is written is
//! put back in all that comrak gives.

use std::collections::HashSet;

/// What stands for what.
#[derive(Default)]
pub(crate) struct StandIns(Vec<(char, char)>);

impl StandIns {
    /// What stands for `written`: what does already, or else the first of
    /// `candidates` that is free. They are as long as it is.
    pub(crate) fn of(
        &mut self,
        written: char,
        candidates: impl IntoIterator<Item = char>,
        free: &mut Free,
    ) -> Option<char> {
        if let Some((stand_in, _)) = self.0.iter().find(|(_, own)| *own == written) {
            return Some(*stand_in);
        }
        let stand_in = candidates.into_iter().find(|&c| free.take(c))?;
        self.0.push((stand_in, written));
        Some(stand_in)
    }

    /// Puts what stands for it in the place of each byte of `text` at `places`
    /// that something stands for, all of them ASCII.
    pub(crate) fn put_in(&self, text: &mut String, places: &[usize]) {
        let mut bytes = std::mem::take(text).into_bytes();
        for &at in places {
            let written = char::from(bytes[at]);
            let own = self.0.iter().find(|(_, own)| *own == written);
            if let Some((stand_in, _)) = own {
                bytes[at] = *stand_in as u8;
            }
        }
        *text = String::from_utf8(bytes).expect("an ASCII character is in the place of another");
    }

    /// Puts back in `text` what is written.
    pub(crate) fn put_back(&self, text: String) -> String {
        if self.0.is_empty() {
            return text;
        }
        let written = |c| self.0.iter().find(|(stand_in, _)| *stand_in == c);
        text.chars()
            .map(|c| written(c).map_or(c, |(_, own)| *own))
            .collect()
    }
}

/// The characters that can be stand-ins still.
pub(crate) struct Free {
    taken: HashSet<char>,
}

impl Free {
    /// Those that `text` does not have, not as an entity with a number either.
    pub(crate) fn beside(text: &str) -> Free {
        let entities = text.split("&#").skip(1).filter_map(|entity| {
            let (digits, radix) = match entity.strip_prefix(['x', 'X']) {
                Some(digits) => (digits, 16),
                None => (entity, 10),
            };
            let end = digits.find(|c: char| !c.is_digit(radix));
            let code = u32::from_str_radix(&digits[..end.unwrap_or(digits.len())], radix);
            code.ok().and_then(char::from_u32)
        });
        Free {
            taken: text.chars().chain(entities).collect(),
        }
    }

    /// Whether `c` was free. It is taken now.
    pub(crate) fn take(&mut self, c: char) -> bool {
        self.taken.insert(c)
    }
}
