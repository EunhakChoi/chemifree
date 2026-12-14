//! Classification of the bond sets that the ring producers emit.
//!
//! A catalog is a list of records, each a bond set. A *selected* record is a cycle of the reduction
//! basis. An *alternative* record is kept beside the basis and takes no part in reduction.
//! [`Classifier::classify`] decides what happens to each emitted bond set, and
//! [`Classifier::finish`] runs the final alternative cleanup.
//!
//! A catalog ID is a record's position. A shorter bond set takes the place of the lowest-ID record
//! among the represented cycles that have the largest bond count. It overwrites that record when
//! the maximum is unique; otherwise that record becomes an alternative. So the outcome depends on
//! the order in which the producer emits sets, which follows the identifiers of the input graph.
//! This is the identifier-tie exception to renumbering invariance: renumbering atoms or bonds can
//! change which of two tied rings keeps its catalog ID. For one input the outcome is exact and
//! deterministic.

use std::cmp::{Ordering, Reverse};

use super::bits::IndexSet;

/// One catalog record: a bond set, and whether it is an alternative rather than a selected cycle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Record {
    /// The bonds of the cycle, as dense bond indices.
    pub(super) bonds: IndexSet,
    /// Whether the record is a retained alternative, which takes no part in reduction.
    pub(super) alternative: bool,
}

/// What [`Classifier::classify`] did with an emitted bond set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Classified {
    /// The bond set is already stored, as a selected cycle or as an alternative. Nothing changed.
    Duplicate,
    /// The bond set is independent of the selected cycles and was appended as a selected cycle.
    Independent,
    /// The bond set has as many bonds as the largest represented cycle and was appended as an
    /// alternative.
    Alternative,
    /// The bond set is shorter than the largest represented cycle, which is the only cycle with
    /// that count. That record now holds the bond set under its own ID.
    ReplacedUnique,
    /// The bond set is shorter than the largest represented cycle, and several represented cycles
    /// tie for that count. The lowest-ID record became an alternative, and the bond set was
    /// appended as a selected cycle.
    ReplacedTied,
    /// The bond set is empty or longer than the largest represented cycle. Nothing changed.
    Rejected,
}

impl Classified {
    /// Whether the bond set entered the catalog, as a record or in place of one.
    #[must_use]
    pub(super) const fn accepted(self) -> bool {
        !matches!(self, Self::Duplicate | Self::Rejected)
    }
}

/// A catalog under construction. A record's position in it is its catalog ID.
#[derive(Clone, Debug, Default)]
pub(super) struct Classifier {
    records: Vec<Record>,
}

impl Classifier {
    /// An empty catalog.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Appends `bonds` as a selected cycle without classifying it. The caller guarantees that the
    /// bond set is non-empty and independent of the selected cycles, as a fundamental cycle is.
    /// Nothing checks this.
    pub(super) fn insert_selected(&mut self, bonds: IndexSet) {
        self.records.push(Record {
            bonds,
            alternative: false,
        });
    }

    /// Classifies `bonds` against the catalog and applies the rule for its class.
    ///
    /// The reduction basis is the selected records at the time of the call. An empty bond set is
    /// not a cycle and is rejected. A bond set that is already stored is a duplicate. A bond set
    /// that the selected cycles do not represent is appended as a selected cycle. Otherwise `m` is
    /// the largest bond count among the represented cycles, and `j` is the lowest catalog ID that
    /// attains it. A longer bond set is rejected. An equal one is appended as an alternative. A
    /// shorter one replaces the cycle at `j` when `j` is the only maximum. When several cycles tie,
    /// the old cycle at `j` becomes an alternative, and the bond set is appended as a selected
    /// cycle.
    #[must_use]
    pub(super) fn classify(&mut self, bonds: IndexSet) -> Classified {
        if bonds.is_empty() {
            return Classified::Rejected;
        }
        if self.records.iter().any(|record| record.bonds == bonds) {
            return Classified::Duplicate;
        }
        let Some(represented) = self.represented_ids(&bonds) else {
            self.records.push(Record {
                bonds,
                alternative: false,
            });
            return Classified::Independent;
        };
        // A nonempty bond set that is in the span of the selected cycles has at least one
        // representing cycle, so `replaced` exists. Without one, nothing is replaced and the bond
        // set is rejected, which leaves the catalog unchanged.
        let Some(replaced) = represented
            .iter()
            .copied()
            .max_by_key(|&id| (self.records[id].bonds.count(), Reverse(id)))
        else {
            return Classified::Rejected;
        };
        let largest = self.records[replaced].bonds.count();
        let tied = represented
            .iter()
            .filter(|&&id| self.records[id].bonds.count() == largest)
            .count()
            > 1;
        match bonds.count().cmp(&largest) {
            Ordering::Greater => Classified::Rejected,
            Ordering::Equal => {
                self.records.push(Record {
                    bonds,
                    alternative: true,
                });
                Classified::Alternative
            }
            Ordering::Less if tied => {
                self.records[replaced].alternative = true;
                self.records.push(Record {
                    bonds,
                    alternative: false,
                });
                Classified::ReplacedTied
            }
            Ordering::Less => {
                self.records[replaced].bonds = bonds;
                Classified::ReplacedUnique
            }
        }
    }

    /// How many selected cycles the catalog holds.
    #[must_use]
    pub(super) fn selected_count(&self) -> usize {
        self.records
            .iter()
            .filter(|record| !record.alternative)
            .count()
    }

    /// Runs the final alternative cleanup and returns the surviving records in catalog order. A
    /// selected cycle always survives. An alternative survives only when the final selected cycles
    /// represent it and its bond count equals the largest bond count among those cycles. The
    /// positions of the survivors are their final catalog IDs.
    #[must_use]
    pub(super) fn finish(self) -> Vec<Record> {
        let basis: Vec<&IndexSet> = self
            .records
            .iter()
            .filter(|record| !record.alternative)
            .map(|record| &record.bonds)
            .collect();
        let reduced = ReducedBasis::new(&basis);
        let keep: Vec<bool> = self
            .records
            .iter()
            .map(|record| !record.alternative || is_retained(&reduced, &basis, &record.bonds))
            .collect();
        self.records
            .into_iter()
            .zip(keep)
            .filter_map(|(record, retain)| retain.then_some(record))
            .collect()
    }

    /// The catalog IDs of the selected cycles that represent `bonds`, ascending, or `None` when
    /// `bonds` lies outside their span.
    fn represented_ids(&self, bonds: &IndexSet) -> Option<Vec<usize>> {
        let selected: Vec<usize> = self
            .records
            .iter()
            .enumerate()
            .filter(|(_, record)| !record.alternative)
            .map(|(id, _)| id)
            .collect();
        let basis: Vec<&IndexSet> = selected.iter().map(|&id| &self.records[id].bonds).collect();
        let positions = ReducedBasis::new(&basis).represent(bonds)?;
        Some(
            positions
                .into_iter()
                .map(|position| selected[position])
                .collect(),
        )
    }
}

/// Whether the alternative `bonds` is represented by the selected cycles in `basis`, and its bond
/// count equals the largest bond count among those cycles.
fn is_retained(reduced: &ReducedBasis, basis: &[&IndexSet], bonds: &IndexSet) -> bool {
    reduced.represent(bonds).is_some_and(|positions| {
        positions
            .iter()
            .map(|&position| basis[position].count())
            .max()
            == Some(bonds.count())
    })
}

/// A reduced basis, built once and used to represent any number of targets.
///
/// The basis is reduced by Gaussian elimination over GF(2). Each row keeps the positions of the
/// basis vectors it is the XOR of, and a pivot, its lowest bond. A row lacks the pivots of the rows
/// before it, so reducing a target by the rows in order clears every pivot it contains. What
/// remains is zero exactly when the target lies in the span.
pub(super) struct ReducedBasis {
    rows: Vec<Row>,
}

impl ReducedBasis {
    /// Reduces `basis`, whose vectors are numbered by their slice positions.
    pub(super) fn new(basis: &[&IndexSet]) -> Self {
        Self {
            rows: reduced_rows(basis),
        }
    }

    /// The positions in the basis whose XOR is `target`, ascending. `None` when `target` is empty
    /// or lies outside the span of the basis. When the basis is independent, as the selected
    /// cycles are, the positions are unique.
    #[must_use]
    pub(super) fn represent(&self, target: &IndexSet) -> Option<Vec<usize>> {
        let mut remainder = target.clone();
        let mut positions = IndexSet::new();
        for row in &self.rows {
            if remainder.contains(row.pivot) {
                remainder.xor_with(&row.vector);
                positions.xor_with(&row.positions);
            }
        }
        if target.is_empty() || !remainder.is_empty() {
            return None;
        }
        Some(positions.iter().collect())
    }
}

/// A row of the elimination: a reduced basis vector, the positions of the basis vectors it is the
/// XOR of, and its pivot.
struct Row {
    vector: IndexSet,
    positions: IndexSet,
    pivot: usize,
}

/// The rows of `basis` that are independent of the earlier basis vectors, in basis order.
fn reduced_rows(basis: &[&IndexSet]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for (position, &vector) in basis.iter().enumerate() {
        let mut reduced = vector.clone();
        let mut positions = IndexSet::from_indices([position]);
        for row in &rows {
            if reduced.contains(row.pivot) {
                reduced.xor_with(&row.vector);
                positions.xor_with(&row.positions);
            }
        }
        if let Some(pivot) = reduced.lowest() {
            rows.push(Row {
                vector: reduced,
                positions,
                pivot,
            });
        }
    }
    rows
}
