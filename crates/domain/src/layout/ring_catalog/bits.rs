//! Index sets for the ring catalog: sets of dense bond or atom indices stored as GF(2) bit vectors.
//!
//! Index `i` is bit `i % 32` of word `i / 32`, the least significant bit being the lowest index.
//! The stored words never end with a zero word, so two sets are equal exactly when their words are,
//! and the derived `Eq` and `Hash` compare sets.

use std::cmp::Ordering;

/// The number of indices that one stored word holds.
const WORD_BITS: usize = 32;

/// A set of dense indices as a GF(2) bit vector. See the module documentation for the layout.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub(super) struct IndexSet {
    words: Vec<u32>,
}

impl IndexSet {
    /// The empty set.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// The set of `indices`. A repeated index is stored once.
    pub(super) fn from_indices(indices: impl IntoIterator<Item = usize>) -> Self {
        let mut set = Self::new();
        for index in indices {
            set.insert(index);
        }
        set
    }

    /// Adds `index`, growing the storage as needed. Indices come from a bounded graph, so the
    /// storage stays bounded by that graph's size.
    pub(super) fn insert(&mut self, index: usize) {
        let (word, bit) = locate(index);
        self.grow_to(word + 1);
        self.words[word] |= 1_u32 << bit;
    }

    /// Removes `index`. An index beyond the stored words is absent already, so nothing happens.
    pub(super) fn remove(&mut self, index: usize) {
        let (word, bit) = locate(index);
        if let Some(value) = self.words.get_mut(word) {
            *value &= !(1_u32 << bit);
            self.trim();
        }
    }

    /// Whether `index` is in the set. An index beyond the stored words is absent.
    #[must_use]
    pub(super) fn contains(&self, index: usize) -> bool {
        let (word, bit) = locate(index);
        self.words
            .get(word)
            .is_some_and(|value| (value & (1_u32 << bit)) != 0)
    }

    /// How many indices the set holds.
    #[must_use]
    pub(super) fn count(&self) -> usize {
        self.words
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }

    /// Whether the set holds no index.
    #[must_use]
    pub(super) fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The smallest index of the set, or `None` when it is empty.
    #[must_use]
    pub(super) fn lowest(&self) -> Option<usize> {
        self.iter().next()
    }

    /// The indices of the set in ascending order.
    pub(super) fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.words
            .iter()
            .enumerate()
            .flat_map(|(word_index, &word)| word_members(word, word_index * WORD_BITS))
    }

    /// The indices that lie in exactly one of the two sets.
    #[must_use]
    pub(super) fn xor(&self, other: &Self) -> Self {
        let mut result = self.clone();
        result.xor_with(other);
        result
    }

    /// Replaces the set with the indices that lie in exactly one of it and `other`.
    pub(super) fn xor_with(&mut self, other: &Self) {
        self.grow_to(other.words.len());
        for (word, other_word) in self.words.iter_mut().zip(&other.words) {
            *word ^= *other_word;
        }
        self.trim();
    }

    /// Adds every index of `other`.
    pub(super) fn union_with(&mut self, other: &Self) {
        self.grow_to(other.words.len());
        for (word, other_word) in self.words.iter_mut().zip(&other.words) {
            *word |= *other_word;
        }
        self.trim();
    }

    /// The indices of `self` that `other` does not hold.
    #[must_use]
    pub(super) fn difference(&self, other: &Self) -> Self {
        let mut result = self.clone();
        for (word, other_word) in result.words.iter_mut().zip(&other.words) {
            *word &= !*other_word;
        }
        result.trim();
        result
    }

    /// Whether the two sets share an index.
    #[must_use]
    pub(super) fn intersects(&self, other: &Self) -> bool {
        self.words
            .iter()
            .zip(&other.words)
            .any(|(word, other_word)| (word & other_word) != 0)
    }

    /// How many indices the two sets share.
    #[must_use]
    pub(super) fn intersection_count(&self, other: &Self) -> usize {
        self.words
            .iter()
            .zip(&other.words)
            .map(|(word, other_word)| (word & other_word).count_ones() as usize)
            .sum()
    }

    /// Whether every index of `self` is in `other`. The empty set is a subset of every set.
    #[must_use]
    pub(super) fn is_subset(&self, other: &Self) -> bool {
        self.words
            .iter()
            .enumerate()
            .all(|(index, word)| (word & !other.word(index)) == 0)
    }

    /// Orders two sets by their ascending members, compared lexicographically with a proper prefix
    /// first. Equal sets compare equal. This is `self.iter().cmp(other.iter())`.
    #[must_use]
    pub(super) fn member_cmp(&self, other: &Self) -> Ordering {
        self.iter().cmp(other.iter())
    }

    /// The order of the retained candidate map. A set whose highest occupied 32-index block is
    /// higher comes later. Among sets with the same highest block, the block values compare as
    /// unsigned integers from the lowest block upward. Stored words are trimmed, so the highest
    /// occupied block is the last stored word, and the stored length gives the first key.
    #[must_use]
    pub(super) fn map_cmp(&self, other: &Self) -> Ordering {
        self.words
            .len()
            .cmp(&other.words.len())
            .then_with(|| self.words.cmp(&other.words))
    }

    /// The stored word at `index`, which is zero beyond the stored words.
    fn word(&self, index: usize) -> u32 {
        self.words.get(index).copied().unwrap_or(0)
    }

    /// Stores at least `len` words, padding with zero words.
    fn grow_to(&mut self, len: usize) {
        if self.words.len() < len {
            self.words.resize(len, 0);
        }
    }

    /// Drops the zero words at the top, which keeps the representation canonical.
    fn trim(&mut self) {
        while self.words.last() == Some(&0) {
            self.words.pop();
        }
    }
}

/// The word and the bit within that word that hold `index`.
fn locate(index: usize) -> (usize, u32) {
    (index / WORD_BITS, (index % WORD_BITS) as u32)
}

/// The indices `base + bit` for the set bits `bit` of `word`, in ascending order.
fn word_members(word: u32, base: usize) -> impl Iterator<Item = usize> {
    let mut remaining = word;
    std::iter::from_fn(move || {
        if remaining == 0 {
            return None;
        }
        let bit = remaining.trailing_zeros() as usize;
        remaining &= remaining - 1;
        Some(base + bit)
    })
}
