//! Exact equal-key introsort for the high-rank contact passes.
//!
//! The permutation of equal keys is part of the producer's output, so this is not a wrapper
//! around a standard library sort. Keys compare by `Ord` alone: no insertion id or other
//! tiebreaker is added. The insertion cutoff, the median sampling, the scan order and the heap
//! tie choices each decide where equal-key items end up, so none of them may be changed alone.

/// Ranges of at most this many items are sorted by insertion.
const INSERTION_MAX: usize = 32;

/// Ranges longer than this many items take the nine-sample median. Ranges of at most this many
/// items take the two ends and the middle.
const SAMPLED_MEDIAN_ABOVE: usize = 41;

/// Sorts `items` ascending by `key`, permuting equal keys exactly as the producer does.
///
/// REA states that a stable replacement changes some outputs, so this permutation is part of the
/// producer and must not be replaced by a stable sort such as `slice::sort_by_key`.
pub(super) fn exact_sort<T: Copy, K: Ord>(items: &mut [T], key: impl Fn(T) -> K) {
    let len = items.len();
    Sorter { items, key }.sort_range(0, len, len);
}

/// One sort in progress: the slice being ordered and the key that orders it.
struct Sorter<'items, T, F> {
    items: &'items mut [T],
    key: F,
}

impl<T: Copy, K: Ord, F: Fn(T) -> K> Sorter<'_, T, F> {
    /// Whether `a` has a strictly smaller key than `b`.
    fn less(&self, a: T, b: T) -> bool {
        (self.key)(a) < (self.key)(b)
    }

    /// Whether `a` and `b` have equal keys.
    fn same_key(&self, a: T, b: T) -> bool {
        !(self.less(a, b) || self.less(b, a))
    }

    /// Sorts `[lo, hi)` by left-to-right stable insertion. A preceding item shifts right only
    /// when the saved item's key is strictly smaller than its key.
    fn insertion(&mut self, lo: usize, hi: usize) {
        for i in lo + 1..hi {
            let saved = self.items[i];
            let mut h = i;
            while h > lo && self.less(saved, self.items[h - 1]) {
                self.items[h] = self.items[h - 1];
                h -= 1;
            }
            self.items[h] = saved;
        }
    }

    /// Orders the positions `a`, `b` and `c` by conditional exchanges, in the order middle/first,
    /// last/middle, middle/first. Afterwards the keys at `a`, `b` and `c` are non-decreasing.
    fn order_three(&mut self, a: usize, b: usize, c: usize) {
        if self.less(self.items[b], self.items[a]) {
            self.items.swap(a, b);
        }
        if self.less(self.items[c], self.items[b]) {
            self.items.swap(c, b);
            if self.less(self.items[b], self.items[a]) {
                self.items.swap(a, b);
            }
        }
    }

    /// Places the pivot candidate of `[lo, last + 1)` at `mid`. A range of at most 41 items orders
    /// `(lo, mid, last)`. A longer one, with spacing `s = length / 8`, orders the groups
    /// `(lo, lo + s, lo + 2s)`, `(mid - s, mid, mid + s)` and `(last - 2s, last - s, last)`, then
    /// `(lo + s, mid, last - s)`, so `mid` ends up holding the median of that last group.
    fn guess_median(&mut self, lo: usize, mid: usize, last: usize) {
        let length = last - lo + 1;
        if length > SAMPLED_MEDIAN_ABOVE {
            let s = length / 8;
            self.order_three(lo, lo + s, lo + 2 * s);
            self.order_three(mid - s, mid, mid + s);
            self.order_three(last - 2 * s, last - s, last);
            self.order_three(lo + s, mid, last - s);
        } else {
            self.order_three(lo, mid, last);
        }
    }

    /// Partitions `[lo, hi)`, which must be longer than `INSERTION_MAX`, around the candidate at
    /// its middle position. Returns `(p, q)`: `[lo, p)` holds keys below the pivot, `[p, q)` keys
    /// equal to it and `[q, hi)` keys above it. The equal interval is never empty.
    fn partition(&mut self, lo: usize, hi: usize) -> (usize, usize) {
        let mid = lo + (hi - lo) / 2;
        self.guess_median(lo, mid, hi - 1);
        let mut p = mid;
        let mut q = mid + 1;
        while lo < p && self.same_key(self.items[p - 1], self.items[p]) {
            p -= 1;
        }
        while q < hi && self.same_key(self.items[q], self.items[p]) {
            q += 1;
        }
        // `items[p]` stays inside the equal interval, so it stands for the pivot key.
        // Scanned: `[left, p)` below the pivot, `[p, q)` equal, `[q, right)` above it.
        // Unscanned: `[lo, left)` and `[right, hi)`.
        let mut left = p;
        let mut right = q;
        loop {
            while right < hi {
                if self.less(self.items[p], self.items[right]) {
                    right += 1;
                } else if self.less(self.items[right], self.items[p]) {
                    break;
                } else {
                    if q != right {
                        self.items.swap(q, right);
                    }
                    q += 1;
                    right += 1;
                }
            }
            while lo < left {
                if self.less(self.items[left - 1], self.items[p]) {
                    left -= 1;
                } else if self.less(self.items[p], self.items[left - 1]) {
                    break;
                } else {
                    p -= 1;
                    if p != left - 1 {
                        self.items.swap(p, left - 1);
                    }
                    left -= 1;
                }
            }
            if left == lo && right == hi {
                return (p, q);
            }
            if left == lo {
                if q != right {
                    self.items.swap(p, q);
                }
                q += 1;
                self.items.swap(p, right);
                p += 1;
                right += 1;
            } else if right == hi {
                left -= 1;
                p -= 1;
                if left != p {
                    self.items.swap(left, p);
                }
                q -= 1;
                self.items.swap(p, q);
            } else {
                left -= 1;
                self.items.swap(right, left);
                right += 1;
            }
        }
    }

    /// Heap-sorts `[lo, hi)`. Used once the partition budget is spent. The maximum heap is built
    /// from the last parent backwards, then each root moves to the end of the unsorted part.
    fn heap_sort(&mut self, lo: usize, hi: usize) {
        let length = hi - lo;
        let mut hole = length / 2;
        while hole > 0 {
            hole -= 1;
            let value = self.items[lo + hole];
            self.adjust(lo, hole, length, value);
        }
        let mut bottom = length;
        while bottom >= 2 {
            bottom -= 1;
            let value = self.items[lo + bottom];
            self.items[lo + bottom] = self.items[lo];
            self.adjust(lo, 0, bottom, value);
        }
    }

    /// Sifts `value` into the heap of the first `bottom` items starting at `lo`, beginning at
    /// `hole`. The hole follows the larger child down to the bottom, taking the right child at
    /// equal keys. A sole left child moves into the hole. The value then rises only while it is
    /// strictly greater than its parent. Requires `bottom >= 1`.
    fn adjust(&mut self, lo: usize, mut hole: usize, bottom: usize, value: T) {
        let top = hole;
        let mut child = hole;
        let max_non_leaf = (bottom - 1) / 2;
        while child < max_non_leaf {
            child = 2 * child + 2;
            if self.less(self.items[lo + child], self.items[lo + child - 1]) {
                child -= 1;
            }
            self.items[lo + hole] = self.items[lo + child];
            hole = child;
        }
        if child == max_non_leaf && bottom.is_multiple_of(2) {
            self.items[lo + hole] = self.items[lo + bottom - 1];
            hole = bottom - 1;
        }
        while top < hole {
            let parent = (hole - 1) / 2;
            if self.less(self.items[lo + parent], value) {
                self.items[lo + hole] = self.items[lo + parent];
                hole = parent;
            } else {
                break;
            }
        }
        self.items[lo + hole] = value;
    }

    /// Sorts `[lo, hi)` with `budget` partition steps available. Each partition shrinks the
    /// budget to `budget / 2 + budget / 4`. A larger range is heap-sorted once the budget is
    /// spent. The smaller unequal side recurses and the other side continues in the loop. When
    /// the two sides are equally long, the right side recurses. The equal interval needs no
    /// recursion, so recursion depth stays logarithmic.
    fn sort_range(&mut self, mut lo: usize, mut hi: usize, mut budget: usize) {
        loop {
            if hi - lo <= INSERTION_MAX {
                self.insertion(lo, hi);
                return;
            }
            if budget == 0 {
                self.heap_sort(lo, hi);
                return;
            }
            let (p, q) = self.partition(lo, hi);
            budget = budget / 2 + budget / 4;
            if p - lo < hi - q {
                self.sort_range(lo, p, budget);
                lo = q;
            } else {
                self.sort_range(q, hi, budget);
                hi = p;
            }
        }
    }
}
