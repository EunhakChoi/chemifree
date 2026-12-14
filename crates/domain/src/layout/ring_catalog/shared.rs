//! Shared-bond grouping of rings given by their ascending member lists, and the sorted-list
//! intersection that it and the ring systems read.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::document::BondId;

/// The shared-bond systems of a list of rings and which rings share more than one bond.
pub(in crate::layout) struct SharedBondGroups {
    /// The system number of each ring. Rings joined by nonempty bond-set intersections,
    /// transitively, share a number; rings that share only atoms do not. Numbers run 0, 1, 2, ...
    /// in order of each system's lowest ring index.
    pub(in crate::layout) systems: Vec<usize>,
    /// Whether the ring shares more than one bond with another ring. Such a pair always lies in
    /// one system, since it shares a bond.
    pub(in crate::layout) multi_bond_overlap: Vec<bool>,
}

/// Groups rings given by their ascending bond lists into shared-bond systems, and flags both rings
/// of each pair that shares more than one bond, in one pass over the pairs.
#[must_use]
pub(in crate::layout) fn group_shared_bonds(rings: &[&[BondId]]) -> SharedBondGroups {
    let mut parent: Vec<usize> = (0..rings.len()).collect();
    let mut multi_bond_overlap = vec![false; rings.len()];
    for (first, first_bonds) in rings.iter().enumerate() {
        for (second, second_bonds) in rings.iter().enumerate().skip(first + 1) {
            let count = intersection_count(first_bonds, second_bonds);
            if count > 0 {
                link(&mut parent, first, second);
            }
            if count > 1 {
                mark(&mut multi_bond_overlap, first);
                mark(&mut multi_bond_overlap, second);
            }
        }
    }
    let mut system_of_root: BTreeMap<usize, usize> = BTreeMap::new();
    let mut systems = Vec::with_capacity(rings.len());
    for index in 0..rings.len() {
        let root = find_root(&mut parent, index);
        let next = system_of_root.len();
        systems.push(*system_of_root.entry(root).or_insert(next));
    }
    SharedBondGroups {
        systems,
        multi_bond_overlap,
    }
}

/// The elements that both slices hold, in ascending order.
///
/// Both slices must be strictly ascending. The condition is checked in debug builds.
#[must_use]
pub(in crate::layout) fn merge_intersection<T: Copy + Ord>(left: &[T], right: &[T]) -> Vec<T> {
    let mut shared = Vec::new();
    walk_intersection(left, right, |item| shared.push(item));
    shared
}

/// How many elements both slices hold, without building them. The inputs follow the rules of
/// [`merge_intersection`].
fn intersection_count<T: Copy + Ord>(left: &[T], right: &[T]) -> usize {
    let mut count = 0;
    walk_intersection(left, right, |_| count += 1);
    count
}

fn walk_intersection<T: Copy + Ord>(left: &[T], right: &[T], mut found: impl FnMut(T)) {
    debug_assert!(
        is_strictly_ascending(left) && is_strictly_ascending(right),
        "ring member lists are stored in strictly ascending order"
    );
    let (mut left_index, mut right_index) = (0, 0);
    while let (Some(a), Some(b)) = (left.get(left_index), right.get(right_index)) {
        match a.cmp(b) {
            Ordering::Less => left_index += 1,
            Ordering::Greater => right_index += 1,
            Ordering::Equal => {
                found(*a);
                left_index += 1;
                right_index += 1;
            }
        }
    }
}

fn is_strictly_ascending<T: Ord>(items: &[T]) -> bool {
    items.windows(2).all(|pair| pair[0] < pair[1])
}

/// Joins the groups of two rings.
///
/// A group's root is its lowest index, so the lower of the two roots survives the join.
fn link(parent: &mut [usize], first: usize, second: usize) {
    let first_root = find_root(parent, first);
    let second_root = find_root(parent, second);
    let (low, high) = if first_root <= second_root {
        (first_root, second_root)
    } else {
        (second_root, first_root)
    };
    parent[high] = low;
}

/// The root of the group that `index` belongs to.
///
/// Indices come from `0..parent.len()`. Path halving shortens later lookups without recursion.
fn find_root(parent: &mut [usize], mut index: usize) -> usize {
    while parent[index] != index {
        let grandparent = parent[parent[index]];
        parent[index] = grandparent;
        index = grandparent;
    }
    index
}

fn mark(flags: &mut [bool], index: usize) {
    if let Some(flag) = flags.get_mut(index) {
        *flag = true;
    }
}
