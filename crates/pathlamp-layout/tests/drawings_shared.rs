//! The drawings of a document as a value (markdown 6,
//! many-formulas-stop-nothing): a clone is the same one until either is
//! changed, and then the other is as it was.

use std::collections::BTreeMap;

use pathlamp_layout::{Drawing, Drawings, DrawnId, PictureSize};
use proptest::prelude::*;

fn sized(cols: u16) -> Drawing {
    Drawing::Picture(PictureSize { cols, rows: 1 })
}

/// The formula `n` of a paragraph.
fn id(n: usize) -> DrawnId {
    DrawnId {
        block: "b1".into(),
        span: Some(n),
    }
}

fn some(count: usize) -> Drawings {
    (0..count).map(|n| (id(n), sized(3))).collect()
}

/// Whether both have one and the same drawing in the memory, so that the
/// drawings were not copied.
fn share(a: &Drawings, b: &Drawings) -> bool {
    a.len() == b.len() && a.values().zip(b.values()).all(|(a, b)| std::ptr::eq(a, b))
}

#[test]
fn a_clone_is_the_same_and_has_copied_no_drawing() {
    let drawings = some(100);
    let clone = drawings.clone();
    assert!(drawings.is_same(&drawings));
    assert!(clone.is_same(&drawings) && drawings.is_same(&clone));
    assert!(share(&drawings, &clone));
    let of_the_clone = clone.clone();
    drop(clone);
    assert!(of_the_clone.is_same(&drawings));
    assert_eq!(of_the_clone, drawings);
}

/// What is read of it makes no other one of it.
#[test]
fn one_that_is_read_stays_the_same() {
    let drawings = some(10);
    let clone = drawings.clone();
    assert_eq!(clone.get(&id(3)), Some(&sized(3)));
    assert_eq!(clone.iter().count(), 10);
    assert_eq!((&clone).into_iter().count(), 10);
    assert_eq!(clone.range(id(4)..).count(), 6);
    assert!(clone.contains_key(&id(9)) && !clone.is_empty());
    assert!(clone.is_same(&drawings));
}

#[test]
fn equal_ones_that_were_made_apart_are_equal_and_not_the_same() {
    let (one, other) = (some(10), some(10));
    assert_eq!(one, other);
    assert!(!one.is_same(&other) && !share(&one, &other));
    assert_ne!(one, some(9));
    let mut changed = some(10);
    changed.insert(id(4), sized(4));
    assert_ne!(one, changed);
}

#[test]
fn a_clone_that_is_changed_leaves_the_other_alone() {
    type Change = fn(&mut Drawings);
    let changes: [(&str, Change); 5] = [
        ("one more", |d| drop(d.insert(id(50), sized(1)))),
        ("another", |d| drop(d.insert(id(5), sized(1)))),
        ("one gone", |d| drop(d.remove(&id(5)))),
        ("some gone", |d| d.retain(|id, _| id.span < Some(5))),
        ("all gone", |d| d.clear()),
    ];
    for (what, change) in changes {
        let drawings = some(10);
        let mut clone = drawings.clone();
        change(&mut clone);
        assert_eq!(drawings, some(10), "{what}");
        assert_ne!(clone, drawings, "{what}");
        assert!(!clone.is_same(&drawings), "{what}");
        // The one it was cloned from, too.
        let (mut drawings, clone) = (drawings, some(10));
        let kept = drawings.clone();
        change(&mut drawings);
        assert_eq!(kept, clone, "{what}");
        assert!(!kept.is_same(&drawings), "{what}");
    }
}

#[derive(Debug, Clone)]
enum Step {
    /// The one at the first place becomes a clone of that at the second.
    Clone(usize, usize),
    Insert(usize, usize, u16),
    Remove(usize, usize),
    Retain(usize, usize),
    Clear(usize),
}

const PLACES: usize = 3;

fn any_step() -> impl Strategy<Value = Step> {
    let of = || 0..PLACES;
    prop_oneof![
        3 => (of(), of()).prop_map(|(to, from)| Step::Clone(to, from)),
        4 => (of(), 0..6usize, 1..4u16).prop_map(|(of, n, cols)| Step::Insert(of, n, cols)),
        2 => (of(), 0..6usize).prop_map(|(of, n)| Step::Remove(of, n)),
        1 => (of(), 0..6usize).prop_map(|(of, n)| Step::Retain(of, n)),
        1 => of().prop_map(Step::Clear),
    ]
}

proptest! {
    /// However they are cloned and changed, each is what a map of its own
    /// would be, and those that are the same are equal.
    #[test]
    fn each_is_as_a_map_of_its_own(steps in prop::collection::vec(any_step(), 1..30)) {
        let mut found: [Drawings; PLACES] = Default::default();
        let mut right: [BTreeMap<DrawnId, Drawing>; PLACES] = Default::default();
        for step in &steps {
            match *step {
                Step::Clone(to, from) => {
                    found[to] = found[from].clone();
                    right[to] = right[from].clone();
                }
                Step::Insert(of, n, cols) => {
                    found[of].insert(id(n), sized(cols));
                    right[of].insert(id(n), sized(cols));
                }
                Step::Remove(of, n) => {
                    found[of].remove(&id(n));
                    right[of].remove(&id(n));
                }
                Step::Retain(of, n) => {
                    found[of].retain(|id, _| id.span < Some(n));
                    right[of].retain(|id, _| id.span < Some(n));
                }
                Step::Clear(of) => {
                    found[of].clear();
                    right[of].clear();
                }
            }
            for (a, of_a) in found.iter().zip(&right) {
                prop_assert_eq!(&**a, of_a);
                for (b, of_b) in found.iter().zip(&right) {
                    prop_assert_eq!(a == b, of_a == of_b);
                    prop_assert!(!a.is_same(b) || of_a == of_b);
                }
            }
        }
    }
}
