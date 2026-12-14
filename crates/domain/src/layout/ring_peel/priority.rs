//! Regular and bridge peel priority scalars and the large-bridge size rule of the P43
//! ring-system planner. Larger wins; an exact tie keeps the earlier ring ID (the caller applies
//! the tie).

use std::fmt;

/// The bridge size limit `T` of the ordinary size policy.
///
/// Use `T=8` ordinarily and `T=99999` in the extended size policy. The limit is separate from the
/// large-ring refusal of the ring catalog.
pub(super) const BRIDGE_SIZE_LIMIT_ORDINARY: usize = 8;

/// The bridge size limit `T` of the extended size policy.
pub(super) const BRIDGE_SIZE_LIMIT_EXTENDED: usize = 99_999;

/// The size policy that selects the bridge size limit `T`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(not(test), expect(dead_code, reason = "used by the P44 bridge peel"))]
pub(super) enum SizePolicy {
    /// The ordinary policy, with `T=8`.
    Ordinary,
    /// The extended policy, with `T=99999`.
    Extended,
}

impl SizePolicy {
    /// Returns the bridge size limit `T` of this policy.
    #[must_use]
    pub(super) const fn bridge_size_limit(self) -> usize {
        match self {
            Self::Ordinary => BRIDGE_SIZE_LIMIT_ORDINARY,
            Self::Extended => BRIDGE_SIZE_LIMIT_EXTENDED,
        }
    }
}

/// The outcome of the large-bridge size rule for one bridge selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum BridgeAdmission {
    /// Retain the bridge selection.
    KeepBridge,
    /// Redirect to the regular-peel admission path.
    RegularAdmission,
}

/// Applies the large-bridge size rule to a bridge selection of `bridge_atoms` atoms.
///
/// The bridge selection is retained when `n<=T`, and then `probe_regular` is not called. For
/// `n>T`, the regular selector is probed once: `true` (a valid regular result) redirects to the
/// regular-peel admission path, and `false` (an absent regular result) also retains the bridge.
///
/// No preliminary regular probe occurs for an ordinary size-eight bridge.
///
/// The later fresh regular selection and the regular-peeling-enabled check belong to the caller
/// (P44). P43 S2 has no caller of this function.
#[must_use]
#[cfg_attr(not(test), expect(dead_code, reason = "used by the P44 bridge peel"))]
pub(super) fn bridge_admission(
    bridge_atoms: usize,
    policy: SizePolicy,
    probe_regular: impl FnOnce() -> bool,
) -> BridgeAdmission {
    if bridge_atoms <= policy.bridge_size_limit() {
        return BridgeAdmission::KeepBridge;
    }
    if probe_regular() {
        BridgeAdmission::RegularAdmission
    } else {
        BridgeAdmission::KeepBridge
    }
}

/// The inputs of [`regular_priority`], named after the letters of the regular rule.
///
/// Every count is a `u16`, which bounds the arithmetic of [`regular_priority`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct RegularInputs {
    /// `N`: the number of atoms of the ring.
    pub atoms: u16,
    /// `S`: the current cardinality of the shared-bond row.
    pub shared_bonds: u16,
    /// `R`: whether the ring is a member of `P\D`, the prepared rings without multi-overlap.
    pub prepared_without_multi_overlap: bool,
    /// `O`: the distinct atoms that are adjacent to a ring atom and lie outside the ring. Used
    /// only when `R` holds.
    pub outside_neighbours: u16,
    /// Whether the current remaining pool intersects `D`, the multi-overlap set.
    pub pool_meets_multi_overlap: bool,
    /// `J`: the ring atoms whose graph degree is greater than two. Used only when the pool meets
    /// `D`.
    pub branched_atoms: u16,
    /// `U`: the exclusive unsaturated bonds of the ring.
    pub exclusive_unsaturated_bonds: u16,
    /// `T` before its size gate: the ring shares a singleton bond with a three-membered ring.
    /// [`regular_priority`] applies the gate that `N` is three.
    pub shares_singleton_bond_with_three_ring: bool,
    /// `F` before its size gate: every bond of the ring is singly shared, so `B(r)` is a subset
    /// of `Q`. [`regular_priority`] applies the gate that `N` is four to eight.
    pub all_bonds_singly_shared: bool,
}

/// The regular peel priority of one ring. A larger value wins.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct RegularPriority(i32);

impl RegularPriority {
    /// Returns the signed priority value.
    #[must_use]
    #[cfg_attr(not(test), expect(dead_code, reason = "used by the P44 bridge peel"))]
    pub(super) const fn value(self) -> i32 {
        self.0
    }
}

/// Computes the regular peel priority of one ring from its [`RegularInputs`].
///
/// The base is the first matching case: `N-200000` when `T`; `20-N` when `N<5` and `R`; `-N`
/// when `N<5` and not `R`; `N-200000` when `N>=9` or `F`; `N-100000` for size six; and `N`
/// otherwise. The priority is the base, minus `1000` when `N-S<2`, minus `100(S+O)`, plus `100`
/// when `J=2`, and minus `1000U`. A larger signed value wins.
///
/// Chemifree policy: the extended size-six preference is not implemented. It belongs to the
/// extended size policy, which is outside P43 S2.
///
/// Overflow: every count is a `u16`, so each is at most 65_535 and `|base| <= 265_535`. The
/// penalties total at most `1_000 + 100 * (2 * 65_535) + 1_000 * 65_535 = 78_643_000`, and the
/// bonus is `100`. Every intermediate value therefore lies within `(-79_000_000, 79_000_000)`,
/// which is inside `i32`, so no operation can overflow.
#[must_use]
pub(super) fn regular_priority(inputs: &RegularInputs) -> RegularPriority {
    let n = i32::from(inputs.atoms);
    let s = i32::from(inputs.shared_bonds);
    let r = inputs.prepared_without_multi_overlap;
    let o = if r {
        i32::from(inputs.outside_neighbours)
    } else {
        0
    };
    let j = if inputs.pool_meets_multi_overlap {
        i32::from(inputs.branched_atoms)
    } else {
        0
    };
    let u = i32::from(inputs.exclusive_unsaturated_bonds);
    let t = n == 3 && inputs.shares_singleton_bond_with_three_ring;
    let f = (4..=8).contains(&n) && inputs.all_bonds_singly_shared;
    let base = if t {
        n - 200_000
    } else if n < 5 && r {
        20 - n
    } else if n < 5 {
        -n
    } else if n >= 9 || f {
        n - 200_000
    } else if n == 6 {
        n - 100_000
    } else {
        n
    };
    let mut priority = base;
    if n - s < 2 {
        priority -= 1000;
    }
    priority -= 100 * (s + o);
    if j == 2 {
        priority += 100;
    }
    priority -= 1000 * u;
    RegularPriority(priority)
}

/// The inputs of [`bridge_priority`], named after the letters of the bridge rule.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct BridgeInputs {
    /// `N`: the number of atoms of the bridge.
    pub atoms: u32,
    /// `G`: the degree excess, supplied by the caller.
    pub degree_excess: u32,
    /// `K`: the mean class, already truncated. The caller defines the classes, and the planner
    /// takes the value as given.
    pub mean_class: u32,
    /// `|B(r) & Q|`: the number of the bridge's bonds in the singly shared set `Q`.
    pub singly_shared_bonds: u32,
    /// `|B(r) & M|`: the number of the bridge's bonds in the multiply shared set `M`.
    pub multi_shared_bonds: u32,
    /// `L`: the lone multi-neighbour count, supplied by the caller.
    pub lone_multi_neighbours: u32,
    /// `V`: the exclusive bond count, supplied by the caller.
    pub exclusive_bonds: u32,
    /// `E`: the extra membership count. It counts only when `V` is positive.
    pub extra_memberships: u32,
    /// `W`: the unsaturated exclusive bond count, supplied by the caller.
    pub unsaturated_exclusive_bonds: u32,
    /// `C`: whether the bridge is regular-compatible. Adds `100000` when set.
    pub regular_compatible: bool,
    /// `X`: whether the bridge carries an extra ring. The penalty of [`bridge_priority`] applies
    /// when `L` is zero or `N` is outside seven through twelve.
    pub extra_ring: bool,
}

/// The bridge peel priority of one bridge. A larger value wins.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct BridgePriority(i32);

impl BridgePriority {
    /// Returns the signed priority value.
    #[must_use]
    #[cfg_attr(not(test), expect(dead_code, reason = "used by the P44 bridge peel"))]
    pub(super) const fn value(self) -> i32 {
        self.0
    }
}

/// The bridge peel priority does not fit a signed 32-bit integer.
///
/// Chemifree policy: a value outside the `i32` range is refused, never wrapped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct BridgePriorityOverflow;

impl fmt::Display for BridgePriorityOverflow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the bridge priority does not fit a signed 32-bit integer")
    }
}

impl std::error::Error for BridgePriorityOverflow {}

/// Computes the bridge peel priority of one bridge from its [`BridgeInputs`].
///
/// Let `S=|B(r) & Q|`, and reset `S` to zero when `N!=6` and `S+|B(r) & M|=N`. The priority is
/// `100[10(10(10((E if V>0 else 0)+10(L-S))-N)-G)-W]+K`, plus `100000` when `C`. When `X` is
/// true and either `L=0` or `N` is outside seven through twelve, subtract `100000000` for size
/// six, `200000000` for size at least eight, and `50000000` for the other sizes.
///
/// The code evaluates the algebraically equal closed form
/// `100000E' + 1000000(L-S) - 10000N - 1000G - 100W + K`, where `E'` is `E` when `V>0` and zero
/// otherwise.
///
/// Chemifree policy: a value outside the signed 32-bit range is refused with
/// [`BridgePriorityOverflow`] and is never wrapped.
///
/// # Errors
///
/// Returns [`BridgePriorityOverflow`] when the priority does not fit a signed 32-bit integer.
#[cfg_attr(not(test), expect(dead_code, reason = "used by the P44 bridge peel"))]
pub(super) fn bridge_priority(
    inputs: &BridgeInputs,
) -> Result<BridgePriority, BridgePriorityOverflow> {
    let n = i64::from(inputs.atoms);
    let q = i64::from(inputs.singly_shared_bonds);
    let m = i64::from(inputs.multi_shared_bonds);
    let s = if n != 6 && q + m == n { 0 } else { q };
    let l = i64::from(inputs.lone_multi_neighbours);
    let e = if inputs.exclusive_bonds > 0 {
        i64::from(inputs.extra_memberships)
    } else {
        0
    };
    // Overflow proof: each `u32` input is at most `u32::MAX`, so each term below has magnitude at
    // most `1_000_000 * u32::MAX < 4.3e15`. At most eight terms are summed, so the sum stays below
    // `4.3e16`, which is far inside `i64`, and no step can overflow.
    let mut value = 100_000 * e + 1_000_000 * (l - s) - 10_000 * n;
    value -= 1_000 * i64::from(inputs.degree_excess);
    value -= 100 * i64::from(inputs.unsaturated_exclusive_bonds);
    value += i64::from(inputs.mean_class);
    if inputs.regular_compatible {
        value += 100_000;
    }
    if inputs.extra_ring && (l == 0 || !(7..=12).contains(&n)) {
        value -= if n == 6 {
            100_000_000
        } else if n >= 8 {
            200_000_000
        } else {
            50_000_000
        };
    }
    i32::try_from(value)
        .map(BridgePriority)
        .map_err(|_| BridgePriorityOverflow)
}

#[cfg(test)]
mod tests {
    use super::super::test_support::mismatch_lines;
    use super::*;
    use std::cell::Cell;
    use std::cmp::Ordering;

    /// Evaluates [`bridge_priority`] and keeps either the value or the overflow refusal.
    fn bridge_value(inputs: &BridgeInputs) -> Result<i32, BridgePriorityOverflow> {
        bridge_priority(inputs).map(BridgePriority::value)
    }

    /// Runs [`bridge_admission`] with a probe that answers `answer`, and returns the outcome together
    /// with the number of probe calls.
    fn admit(bridge_atoms: usize, policy: SizePolicy, answer: bool) -> (BridgeAdmission, usize) {
        let calls = Cell::new(0_usize);
        let admission = bridge_admission(bridge_atoms, policy, || {
            calls.set(calls.get() + 1);
            answer
        });
        (admission, calls.get())
    }

    #[test]
    fn regular_priority_follows_the_base_precedence_penalties_and_weights() {
        // Each row is the base of its first matching case, minus 1000 when N-S<2, minus 100(S+O),
        // plus 100 when J=2, minus 1000U. O counts only with R, and J counts only when the pool meets
        // D. T needs size three and F needs size four to eight; the caller supplies both flags.
        let cases = [
            // Base 6-100000 = -99994. N-S=5, so only the 100S penalty applies.
            (
                "N=6, S=1",
                RegularInputs {
                    atoms: 6,
                    shared_bonds: 1,
                    ..RegularInputs::default()
                },
                -100_094,
            ),
            // Base 8. N-S=1 costs 1000 and 100S costs 700.
            (
                "N=8, S=7",
                RegularInputs {
                    atoms: 8,
                    shared_bonds: 7,
                    ..RegularInputs::default()
                },
                -1_692,
            ),
            // Base 20-3 = 17 with R, and 100S costs 100.
            (
                "N=3, S=1, R",
                RegularInputs {
                    atoms: 3,
                    shared_bonds: 1,
                    prepared_without_multi_overlap: true,
                    ..RegularInputs::default()
                },
                -83,
            ),
            // Base -3 without R, and 100S costs 100.
            (
                "N=3, S=1, not R",
                RegularInputs {
                    atoms: 3,
                    shared_bonds: 1,
                    ..RegularInputs::default()
                },
                -103,
            ),
            // Base 20-4 = 16 with R. 100(S+O) = 100(1+2) = 300.
            (
                "N=4, S=1, R, O=2",
                RegularInputs {
                    atoms: 4,
                    shared_bonds: 1,
                    prepared_without_multi_overlap: true,
                    outside_neighbours: 2,
                    ..RegularInputs::default()
                },
                -284,
            ),
            // Without R, O is gated to zero: base -4, and 100S costs 100.
            (
                "N=4, S=1, not R, O=2",
                RegularInputs {
                    atoms: 4,
                    shared_bonds: 1,
                    outside_neighbours: 2,
                    ..RegularInputs::default()
                },
                -104,
            ),
            // T at size three: base 3-200000 = -199997, and 100S costs 100.
            (
                "N=3, S=1, T",
                RegularInputs {
                    atoms: 3,
                    shared_bonds: 1,
                    shares_singleton_bond_with_three_ring: true,
                    ..RegularInputs::default()
                },
                -200_097,
            ),
            // T does not apply at size four, so the base is -4 and the total is -104.
            (
                "N=4, S=1, T",
                RegularInputs {
                    atoms: 4,
                    shared_bonds: 1,
                    shares_singleton_bond_with_three_ring: true,
                    ..RegularInputs::default()
                },
                -104,
            ),
            // Base 9-200000 = -199991, and 100S costs 100.
            (
                "N=9, S=1",
                RegularInputs {
                    atoms: 9,
                    shared_bonds: 1,
                    ..RegularInputs::default()
                },
                -200_091,
            ),
            // F at size five: base 5-200000 = -199995, N-S=0 costs 1000, and 100S costs 500.
            (
                "N=5, S=5, F",
                RegularInputs {
                    atoms: 5,
                    shared_bonds: 5,
                    all_bonds_singly_shared: true,
                    ..RegularInputs::default()
                },
                -201_495,
            ),
            // Base 5, and 100S costs 100.
            (
                "N=5, S=1",
                RegularInputs {
                    atoms: 5,
                    shared_bonds: 1,
                    ..RegularInputs::default()
                },
                -95,
            ),
            // The F gate stops at eight. At nine the base is N-200000 by N>=9 either way.
            (
                "N=9, S=1, F",
                RegularInputs {
                    atoms: 9,
                    shared_bonds: 1,
                    all_bonds_singly_shared: true,
                    ..RegularInputs::default()
                },
                -200_091,
            ),
            // Base 7, and 100S costs 100.
            (
                "N=7, S=1",
                RegularInputs {
                    atoms: 7,
                    shared_bonds: 1,
                    ..RegularInputs::default()
                },
                -93,
            ),
            // The pool meets D and J=2 adds 100 to the -93 of the row above.
            (
                "N=7, S=1, pool meets D, J=2",
                RegularInputs {
                    atoms: 7,
                    shared_bonds: 1,
                    pool_meets_multi_overlap: true,
                    branched_atoms: 2,
                    ..RegularInputs::default()
                },
                7,
            ),
            // Only J=2 earns the bonus, so J=3 leaves the -93.
            (
                "N=7, S=1, pool meets D, J=3",
                RegularInputs {
                    atoms: 7,
                    shared_bonds: 1,
                    pool_meets_multi_overlap: true,
                    branched_atoms: 3,
                    ..RegularInputs::default()
                },
                -93,
            ),
            // The pool misses D, so J is gated to zero and the bonus does not apply.
            (
                "N=7, S=1, pool misses D, J=2",
                RegularInputs {
                    atoms: 7,
                    shared_bonds: 1,
                    branched_atoms: 2,
                    ..RegularInputs::default()
                },
                -93,
            ),
            // Base -99994, minus 100 for S, and minus 2000 for U=2.
            (
                "N=6, S=1, U=2",
                RegularInputs {
                    atoms: 6,
                    shared_bonds: 1,
                    exclusive_unsaturated_bonds: 2,
                    ..RegularInputs::default()
                },
                -102_094,
            ),
            // Base -99994. N-S=1 costs 1000, and 100S costs 500.
            (
                "N=6, S=5",
                RegularInputs {
                    atoms: 6,
                    shared_bonds: 5,
                    ..RegularInputs::default()
                },
                -101_494,
            ),
            // Base -99994. N-S=2 costs nothing extra, and 100S costs 400.
            (
                "N=6, S=4",
                RegularInputs {
                    atoms: 6,
                    shared_bonds: 4,
                    ..RegularInputs::default()
                },
                -100_394,
            ),
            // F applies before the size-six term: base 6-200000 = -199994, and 100S costs 100.
            (
                "N=6, S=1, F",
                RegularInputs {
                    atoms: 6,
                    shared_bonds: 1,
                    all_bonds_singly_shared: true,
                    ..RegularInputs::default()
                },
                -200_094,
            ),
        ];
        let mismatches = mismatch_lines(cases, |inputs| regular_priority(inputs).value());
        assert!(
            mismatches.is_empty(),
            "regular priority mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn regular_priority_extremes_do_not_overflow() {
        // Every count is u16::MAX, which is 65535. The base is N-200000 = -134465 since N>=9. N-S=0
        // costs 1000, 1000U costs 65535000, and 100S costs 6553500. O is zero without R, so the total
        // is -72223965. With R, O = 65535 adds another 6553500, which gives -78777465. J is not 2, so
        // no bonus applies.
        let every_count_max = RegularInputs {
            atoms: u16::MAX,
            shared_bonds: u16::MAX,
            outside_neighbours: u16::MAX,
            pool_meets_multi_overlap: true,
            branched_atoms: u16::MAX,
            exclusive_unsaturated_bonds: u16::MAX,
            ..RegularInputs::default()
        };
        let cases = [
            (
                "every count u16::MAX, R false",
                every_count_max,
                -72_223_965,
            ),
            (
                "every count u16::MAX, R true",
                RegularInputs {
                    prepared_without_multi_overlap: true,
                    ..every_count_max
                },
                -78_777_465,
            ),
        ];
        let mismatches = mismatch_lines(cases, |inputs| regular_priority(inputs).value());
        assert!(
            mismatches.is_empty(),
            "regular extreme mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn regular_priority_orders_the_larger_scalar_as_the_winner() {
        let five_atoms: RegularPriority = regular_priority(&RegularInputs {
            atoms: 5,
            shared_bonds: 1,
            ..RegularInputs::default()
        });
        let six_atoms: RegularPriority = regular_priority(&RegularInputs {
            atoms: 6,
            shared_bonds: 1,
            ..RegularInputs::default()
        });
        assert_eq!(
            five_atoms.cmp(&six_atoms),
            Ordering::Greater,
            "N=5,S=1 ({five_atoms:?}, scalar -95) must win over N=6,S=1 ({six_atoms:?}, scalar -100094)"
        );
    }

    #[test]
    fn bridge_priority_follows_the_closed_form_and_its_gates() {
        // The value is 100000E' + 1000000(L-S) - 10000N - 1000G - 100W + K, plus 100000 when C. E' is E
        // only when V>0. S is reset to zero when N!=6 and Q+M=N. The X penalty applies when X holds
        // and either L=0 or N is outside seven through twelve: it is 100000000 at size six,
        // 200000000 at size eight or more, and 50000000 for the other sizes.
        let cases = [
            // Base -10000N = -60000, and nothing else applies.
            (
                "N=6, nothing else",
                BridgeInputs {
                    atoms: 6,
                    ..BridgeInputs::default()
                },
                Ok(-60_000),
            ),
            // The size-six penalty of 100000000 applies because L=0.
            (
                "N=6, X, L=0",
                BridgeInputs {
                    atoms: 6,
                    extra_ring: true,
                    ..BridgeInputs::default()
                },
                Ok(-100_060_000),
            ),
            // L=1 does not stop the penalty at size six, because six is outside seven to twelve.
            (
                "N=6, X, L=1",
                BridgeInputs {
                    atoms: 6,
                    extra_ring: true,
                    lone_multi_neighbours: 1,
                    ..BridgeInputs::default()
                },
                Ok(-99_060_000),
            ),
            // Size eight with L=0 takes the 200000000 penalty: -80000 - 200000000.
            (
                "N=8, X, L=0",
                BridgeInputs {
                    atoms: 8,
                    extra_ring: true,
                    ..BridgeInputs::default()
                },
                Ok(-200_080_000),
            ),
            // Size seven with L=0 takes the 50000000 penalty: -70000 - 50000000.
            (
                "N=7, X, L=0",
                BridgeInputs {
                    atoms: 7,
                    extra_ring: true,
                    ..BridgeInputs::default()
                },
                Ok(-50_070_000),
            ),
            // L=1 inside seven to twelve removes the penalty: 1000000 - 70000.
            (
                "N=7, X, L=1",
                BridgeInputs {
                    atoms: 7,
                    extra_ring: true,
                    lone_multi_neighbours: 1,
                    ..BridgeInputs::default()
                },
                Ok(930_000),
            ),
            // Size thirteen is outside seven to twelve: 1000000 - 130000 - 200000000.
            (
                "N=13, X, L=1",
                BridgeInputs {
                    atoms: 13,
                    extra_ring: true,
                    lone_multi_neighbours: 1,
                    ..BridgeInputs::default()
                },
                Ok(-199_130_000),
            ),
            // Q+M=N=5 resets S to zero, so only -50000 remains.
            (
                "N=5, Q=3, M=2",
                BridgeInputs {
                    atoms: 5,
                    singly_shared_bonds: 3,
                    multi_shared_bonds: 2,
                    ..BridgeInputs::default()
                },
                Ok(-50_000),
            ),
            // Q+M=4 is not N=5, so S stays 3: -3000000 - 50000.
            (
                "N=5, Q=3, M=1",
                BridgeInputs {
                    atoms: 5,
                    singly_shared_bonds: 3,
                    multi_shared_bonds: 1,
                    ..BridgeInputs::default()
                },
                Ok(-3_050_000),
            ),
            // Size six never resets S, so S=4: -4000000 - 60000.
            (
                "N=6, Q=4, M=2",
                BridgeInputs {
                    atoms: 6,
                    singly_shared_bonds: 4,
                    multi_shared_bonds: 2,
                    ..BridgeInputs::default()
                },
                Ok(-4_060_000),
            ),
            // V=0 gates E to zero, so E=5 has no effect.
            (
                "N=6, V=0, E=5",
                BridgeInputs {
                    atoms: 6,
                    extra_memberships: 5,
                    ..BridgeInputs::default()
                },
                Ok(-60_000),
            ),
            // V=1 lets E count: 100000*5 - 60000.
            (
                "N=6, V=1, E=5",
                BridgeInputs {
                    atoms: 6,
                    exclusive_bonds: 1,
                    extra_memberships: 5,
                    ..BridgeInputs::default()
                },
                Ok(440_000),
            ),
            // G=2 costs 1000 per unit.
            (
                "N=6, G=2",
                BridgeInputs {
                    atoms: 6,
                    degree_excess: 2,
                    ..BridgeInputs::default()
                },
                Ok(-62_000),
            ),
            // W=3 costs 100 per unit.
            (
                "N=6, W=3",
                BridgeInputs {
                    atoms: 6,
                    unsaturated_exclusive_bonds: 3,
                    ..BridgeInputs::default()
                },
                Ok(-60_300),
            ),
            // K is added as given.
            (
                "N=6, K=7",
                BridgeInputs {
                    atoms: 6,
                    mean_class: 7,
                    ..BridgeInputs::default()
                },
                Ok(-59_993),
            ),
            // C adds 100000.
            (
                "N=6, C",
                BridgeInputs {
                    atoms: 6,
                    regular_compatible: true,
                    ..BridgeInputs::default()
                },
                Ok(40_000),
            ),
            // L=2 adds 1000000 per unit of L-S: 2000000 - 60000.
            (
                "N=6, L=2",
                BridgeInputs {
                    atoms: 6,
                    lone_multi_neighbours: 2,
                    ..BridgeInputs::default()
                },
                Ok(1_940_000),
            ),
        ];
        let mismatches = mismatch_lines(cases, bridge_value);
        assert!(
            mismatches.is_empty(),
            "bridge priority mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn bridge_priority_reports_overflow_instead_of_wrapping() {
        let cases = [
            // 100000*21475 - 60000 = 2147440000, which is below i32::MAX = 2147483647.
            (
                "N=6, V=1, E=21475",
                BridgeInputs {
                    atoms: 6,
                    exclusive_bonds: 1,
                    extra_memberships: 21_475,
                    ..BridgeInputs::default()
                },
                Ok(2_147_440_000),
            ),
            // 100000*21476 - 60000 = 2147540000, which is above i32::MAX.
            (
                "N=6, V=1, E=21476",
                BridgeInputs {
                    atoms: 6,
                    exclusive_bonds: 1,
                    extra_memberships: 21_476,
                    ..BridgeInputs::default()
                },
                Err(BridgePriorityOverflow),
            ),
            // Q=u32::MAX makes S about 4.3e9, so the value is about -4.3e15, far below i32::MIN.
            (
                "N=13, X, L=0, Q=u32::MAX",
                BridgeInputs {
                    atoms: 13,
                    extra_ring: true,
                    singly_shared_bonds: u32::MAX,
                    ..BridgeInputs::default()
                },
                Err(BridgePriorityOverflow),
            ),
        ];
        let mismatches = mismatch_lines(cases, bridge_value);
        assert!(
            mismatches.is_empty(),
            "bridge overflow mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn bridge_admission_probes_only_above_the_limit() {
        // The probe is never called at or below the limit, and it is called once above it.
        let cases = [
            (
                "ordinary, n=8, probe true",
                (8, SizePolicy::Ordinary, true),
                (BridgeAdmission::KeepBridge, 0),
            ),
            (
                "ordinary, n=9, probe false",
                (9, SizePolicy::Ordinary, false),
                (BridgeAdmission::KeepBridge, 1),
            ),
            (
                "ordinary, n=9, probe true",
                (9, SizePolicy::Ordinary, true),
                (BridgeAdmission::RegularAdmission, 1),
            ),
            (
                "extended, n=9, probe true",
                (9, SizePolicy::Extended, true),
                (BridgeAdmission::KeepBridge, 0),
            ),
            (
                "extended, n=99999, probe true",
                (99_999, SizePolicy::Extended, true),
                (BridgeAdmission::KeepBridge, 0),
            ),
            (
                "extended, n=100000, probe true",
                (100_000, SizePolicy::Extended, true),
                (BridgeAdmission::RegularAdmission, 1),
            ),
        ];
        let mismatches = mismatch_lines(cases, |&(bridge_atoms, policy, answer)| {
            admit(bridge_atoms, policy, answer)
        });
        assert!(
            mismatches.is_empty(),
            "bridge admission mismatches:\n{}",
            mismatches.join("\n")
        );
    }

    #[test]
    fn bridge_size_limits_match_the_documented_values() {
        assert_eq!(
            BRIDGE_SIZE_LIMIT_ORDINARY, 8,
            "the ordinary bridge limit is T=8"
        );
        assert_eq!(
            BRIDGE_SIZE_LIMIT_EXTENDED, 99_999,
            "the extended bridge limit is T=99999"
        );
        assert_eq!(
            SizePolicy::Ordinary.bridge_size_limit(),
            8,
            "the ordinary policy selects T=8"
        );
        assert_eq!(
            SizePolicy::Extended.bridge_size_limit(),
            99_999,
            "the extended policy selects T=99999"
        );
    }
}
