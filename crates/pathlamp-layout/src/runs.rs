//! The runs of a row: what the blocks around the text draw before it, which
//! the rows of a block share, and the row's own.

use std::iter::Chain;
use std::ops::Index;
use std::slice;
use std::sync::Arc;

use crate::Run;

/// The runs of a [`Line`](crate::Line), from the left, read as one list.
///
/// What the containers of a block draw before its rows (bars, indents) is the
/// same on each of them but the first, and there may be one run for each of
/// many containers. So the rows share it, and changing the text of one row,
/// its [own](Runs::own_mut) runs, leaves it as it is. Two lists of the same
/// runs are equal however much of them is shared.
#[derive(Clone, Default)]
pub struct Runs {
    /// What is drawn before the text; `None` when nothing is, never empty.
    before: Option<Arc<Vec<Run>>>,
    /// A slice, as a `Vec` that gets one run takes room for four.
    own: Box<[Run]>,
}

/// The runs of a row, from the left; see [`Runs::iter`].
pub type RunsIter<'a> = Chain<slice::Iter<'a, Run>, slice::Iter<'a, Run>>;

impl Runs {
    /// The runs `own` behind those that other rows have too.
    pub(crate) fn behind(before: Option<Arc<Vec<Run>>>, own: Vec<Run>) -> Runs {
        debug_assert!(before.as_ref().is_none_or(|before| !before.is_empty()));
        Runs {
            before,
            own: own.into_boxed_slice(),
        }
    }

    /// Those that the rows of a block share.
    pub(crate) fn before(&self) -> &[Run] {
        self.before.as_ref().map_or(&[], |before| before)
    }

    pub(crate) fn own(&self) -> &[Run] {
        &self.own
    }

    /// The row's own runs, which it has none of afterwards.
    pub(crate) fn take_own(&mut self) -> Vec<Run> {
        std::mem::take(&mut self.own).into_vec()
    }

    pub(crate) fn set_own(&mut self, own: Vec<Run>) {
        self.own = own.into_boxed_slice();
    }

    /// The runs of the row's text, without what its containers, or a heading's
    /// mark, draw before it.
    pub fn own_mut(&mut self) -> &mut [Run] {
        &mut self.own
    }

    pub fn iter(&self) -> RunsIter<'_> {
        self.before().iter().chain(self.own.iter())
    }

    pub fn len(&self) -> usize {
        self.before().len() + self.own.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn last(&self) -> Option<&Run> {
        self.own.last().or_else(|| self.before().last())
    }
}

/// The run at a place counted from the left, as in a slice.
impl Index<usize> for Runs {
    type Output = Run;

    fn index(&self, index: usize) -> &Run {
        let before = self.before();
        match index.checked_sub(before.len()) {
            Some(own) => &self.own[own],
            None => &before[index],
        }
    }
}

impl PartialEq for Runs {
    fn eq(&self, other: &Runs) -> bool {
        self.len() == other.len() && self.iter().eq(other)
    }
}

impl Eq for Runs {}

impl PartialEq<Vec<Run>> for Runs {
    fn eq(&self, other: &Vec<Run>) -> bool {
        self.len() == other.len() && self.iter().eq(other)
    }
}

/// As a list of the runs.
impl std::fmt::Debug for Runs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self).finish()
    }
}

impl<'a> IntoIterator for &'a Runs {
    type Item = &'a Run;
    type IntoIter = RunsIter<'a>;

    fn into_iter(self) -> RunsIter<'a> {
        self.iter()
    }
}

/// The runs one by one, those that are shared copied.
impl IntoIterator for Runs {
    type Item = Run;
    type IntoIter = std::vec::IntoIter<Run>;

    fn into_iter(mut self) -> Self::IntoIter {
        let mut all = self.before().to_vec();
        all.append(&mut self.take_own());
        all.into_iter()
    }
}

/// The runs all the row's own.
impl FromIterator<Run> for Runs {
    fn from_iter<I: IntoIterator<Item = Run>>(runs: I) -> Runs {
        Runs {
            before: None,
            own: runs.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Run {
        Run {
            text: text.to_owned(),
            class: "text".to_owned(),
            link: None,
            style: None,
        }
    }

    /// The runs `texts`, the first `shared` of them shared.
    fn cut(texts: &[&str], shared: usize) -> Runs {
        let mut before: Vec<Run> = texts.iter().map(|text| run(text)).collect();
        let own = before.split_off(shared);
        Runs::behind((shared > 0).then(|| Arc::new(before)), own)
    }

    #[test]
    fn runs_are_one_list_wherever_they_are_cut() {
        for texts in [&["a", "b", "c"][..], &["a"], &[]] {
            let list: Vec<Run> = texts.iter().map(|text| run(text)).collect();
            for shared in 0..=texts.len() {
                let runs = cut(texts, shared);
                assert_eq!(runs, list);
                assert_eq!(runs, list.iter().cloned().collect::<Runs>());
                assert_eq!(format!("{runs:?} {runs:#?}"), format!("{list:?} {list:#?}"));
                assert_eq!((runs.len(), runs.is_empty()), (list.len(), list.is_empty()));
                assert_eq!(runs.last(), list.last());
                assert!(runs.clone().into_iter().eq(list.iter().cloned()));
                assert!(runs.iter().rev().eq(list.iter().rev()));
                assert!((0..list.len()).all(|i| runs[i] == list[i]));
            }
        }
        assert_ne!(cut(&["a", "b"], 1), cut(&["a", "c"], 1));
        assert_ne!(cut(&["a", "b"], 1), cut(&["a"], 1));
        assert_ne!(cut(&["a", "b"], 1), cut(&["c", "b"], 1));
    }

    #[test]
    fn a_change_of_the_own_runs_leaves_the_rows_that_share_the_others() {
        let mut one = cut(&["| ", "a"], 1);
        let other = one.clone();
        for own in one.own_mut() {
            own.class = "strong".to_owned();
        }
        assert_eq!(one[0], other[0]);
        assert_eq!((&*one[1].class, &*other[1].class), ("strong", "text"));
    }

    /// There is one in every row, also of a file without containers.
    #[test]
    fn the_runs_of_a_row_take_no_more_than_a_list_of_them_did() {
        assert_eq!(size_of::<Runs>(), size_of::<Vec<Run>>());
    }
}
