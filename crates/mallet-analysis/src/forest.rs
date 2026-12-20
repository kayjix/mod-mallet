//! Groups of things that were joined, kept as a forest of parents: each
//! thing names another of its group, and the one that names itself is the
//! group's root. The generator of paths, the audit and the joint repair all
//! sort floors, triangles and corners into groups this way; this is the one
//! copy of it.
//!
//! A forest starts as `(0..count).collect()`: everything alone. A number
//! that is not in the forest is its own root and joins nothing, so nonsense
//! in what was read never panics here.

/// The root of the group `at` belongs to. The way to it is shortened as it
/// is walked, which changes no group and no root.
pub(crate) fn root(parent: &mut [usize], mut at: usize) -> usize {
    while let Some(&up) = parent.get(at) {
        if up == at {
            break;
        }
        let grand = parent.get(up).copied().unwrap_or(up);
        if let Some(slot) = parent.get_mut(at) {
            *slot = grand;
        }
        at = grand;
    }
    at
}

/// Joins the groups of `a` and `b`: the root of `a`'s group names the root
/// of `b`'s, which stays the root of both. Nothing is joined to a number
/// that is not in the forest.
pub(crate) fn join(parent: &mut [usize], a: usize, b: usize) {
    let (from, to) = (root(parent, a), root(parent, b));
    if from != to
        && to < parent.len()
        && let Some(slot) = parent.get_mut(from)
    {
        *slot = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn what_was_joined_has_one_root_and_the_rest_stays_alone() {
        let mut parent: Vec<usize> = (0..6).collect();
        join(&mut parent, 0, 1);
        join(&mut parent, 1, 2);
        join(&mut parent, 4, 5);
        assert_eq!(root(&mut parent, 0), root(&mut parent, 2));
        assert_eq!(root(&mut parent, 4), root(&mut parent, 5));
        assert_ne!(root(&mut parent, 0), root(&mut parent, 4));
        assert_eq!(root(&mut parent, 3), 3);
        // The second of a join stays the root.
        assert_eq!(root(&mut parent, 0), 2);
    }

    proptest! {
        #[test]
        fn numbers_outside_the_forest_never_panic(
            count in 0usize..40,
            joins in proptest::collection::vec((0usize..60, 0usize..60), 0..40),
        ) {
            let mut parent: Vec<usize> = (0..count).collect();
            for (a, b) in joins {
                join(&mut parent, a, b);
                if a >= parent.len() {
                    prop_assert_eq!(root(&mut parent, a), a);
                }
                if a < parent.len() && b < parent.len() {
                    prop_assert_eq!(root(&mut parent, a), root(&mut parent, b));
                }
            }
        }
    }
}
