//! The fused ring-system unit of the chain layout (P43 S3): the unit that a system of ortho-fused
//! rings forms in the tree of its component, and its world placement. A simple ring is one unit of
//! that tree, and so is a whole fused system. The units that hang from its members are its
//! children. The placements below take the frame that `fused_frame` builds for a system.
//!
//! [`entered`] and [`rooted`] build the unit without geometry: its members in ascending order, the
//! units that hang from each member, the member codes, the height, the size and the unit code.
//! [`entered_placement`] and [`root_placement`] then place it. They read the frame's local
//! positions, its exterior sectors and its system neighbours.
//!
//! # Chemifree policies
//!
//! REA states no rule for the orientation of a fused system or for the exits of its fusion atoms.
//! These policies fill that gap with the simplest deterministic rules that the placement needs.
//!
//! 1. The unit code is `{#`, the code of the bond from the parent (or `-` for a free root), `;`,
//!    the sorted member tokens, `;;`, the sorted bond tokens and `}`. A member token is the depth
//!    of the member, its degree and its member code, as `{depth},{degree}{code}`. The depth is the
//!    number of system bonds from the entry, and the degree is the number of system neighbours. A
//!    bond token is the smaller of its two readings, each one written as
//!    `{depth},{code}~{bond code}~{depth},{code}` and read from one end. The code is an invariant
//!    of the system from its entry, not a canonical form.
//! 2. A free root is the entry with the smallest (unit code, identifier), taken with the order `-`,
//!    among the members with two system neighbours. When no member has two, every member is a
//!    candidate.
//! 3. The mirror is chosen by the embedding code. The walk starts at the entry and visits the
//!    members breadth first. Each member lists its system neighbours by angle, counted from its
//!    reference direction: the entry's exterior bisector for the entry, and the direction to the
//!    member the walk found it from for every other member. Each neighbour takes the next number
//!    when it is first listed. The system is mirrored when the mirror image's embedding code is
//!    smaller. A tie keeps the frame as it was built.
//! 4. An entered system takes its parent in the first slot of its entry's exterior sector, as the
//!    P42 ring rule does. So the entry's bisector is the slot's angle plus 180 degrees minus that
//!    slot's offset, which puts the parent at that offset from the bisector. A free root turns its
//!    entry's exterior bisector to 0 degrees, with the entry at the origin. The chain module
//!    recentres a free component afterwards.
//! 5. Every other member places its child units in its own exterior sector, at the P42 offsets and
//!    in the P42 slot order, as a ring member does.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};

use crate::document::{AtomId, BondId};

use super::Preparation;
use super::chain::{Coord, Slot, along, bearing, child_units, code_from, normalized, unit};
use super::fused_frame::SystemFrame;
use super::ring::{Member, exterior_slot, wedge_offsets};

/// A fused ring-system unit: its members ascending, each with the units that hang from it.
pub(super) struct SystemNode {
    /// The position of the system in `Preparation::fused`, which is also the position of its frame.
    pub(super) system: usize,
    /// The member that the parent bond reaches, or the chosen member of a free root.
    pub(super) entry: AtomId,
    /// Every member, ascending by atom, with its exocyclic units in rank order.
    pub(super) members: Vec<Member>,
    /// The member code of each member: `(`, its label, `;`, its child codes in byte order, `)`.
    pub(super) codes: BTreeMap<AtomId, String>,
    /// The most unit edges from this unit down to a leaf unit.
    pub(super) height: usize,
    /// The number of atoms in this unit, members included.
    pub(super) size: usize,
    /// The unit code. See policy 1 in the module documentation.
    pub(super) code: String,
}

/// The world placement of a system unit.
pub(super) struct SystemPlacement {
    /// The position of each member, aligned with `SystemNode::members`.
    pub(super) positions: Vec<Coord>,
    /// The slots of each member's child units, aligned with `SystemNode::members`.
    pub(super) slots: Vec<Vec<Slot>>,
}

/// Where the entry of a placed system sits: its position, the world direction of its exterior
/// bisector, and the offsets of the child units that it keeps. The slot of its parent is not among
/// them.
struct Seat {
    at: Coord,
    bisector: f64,
    offsets: Vec<f64>,
}

/// The unit of the system that holds `entry`, entered at `entry` from `parent`: the atom the walk
/// comes from and the bond it crosses. See policy 1 for the code.
#[must_use]
pub(super) fn entered(prep: &Preparation, entry: AtomId, parent: (AtomId, BondId)) -> SystemNode {
    let (from, bond) = parent;
    let system = system_of(prep, entry);
    let (members, codes) = members_of(prep, system, Some(from));
    let order = code_from(prep, bond, from);
    let code = system_code(prep, system, &codes, entry, &order);
    SystemNode::new(system, entry, members, codes, code)
}

/// The unit of the system that holds `member`, as a free root. The entry is chosen by policy 2.
#[must_use]
pub(super) fn rooted(prep: &Preparation, member: AtomId) -> SystemNode {
    let system = system_of(prep, member);
    let (members, codes) = members_of(prep, system, None);
    let atoms: Vec<AtomId> = members.iter().map(|item| item.atom).collect();
    let degree_two: Vec<AtomId> = atoms
        .iter()
        .copied()
        .filter(|&atom| system_neighbours(prep, system, atom).len() == 2)
        .collect();
    let candidates = if degree_two.is_empty() {
        atoms
    } else {
        degree_two
    };
    let (code, entry) = candidates
        .into_iter()
        .map(|candidate| (system_code(prep, system, &codes, candidate, "-"), candidate))
        .min()
        .expect("a system has at least one member");
    SystemNode::new(system, entry, members, codes, code)
}

/// The placement of `node` entered through `slot` from `parent_at`. The entry lies `length` pt from
/// `parent_at` in the direction of `slot`, and the parent takes the first slot of the entry's
/// sector.
#[must_use]
pub(super) fn entered_placement(
    prep: &Preparation,
    node: &SystemNode,
    frame: &SystemFrame,
    parent_at: Coord,
    slot: Slot,
    length: f64,
) -> SystemPlacement {
    let count = 1 + entry_member(node).children.len();
    let offsets = wedge_offsets(frame.sectors[&node.entry].width, count, slot.turn);
    let (parent_offset, kept) = offsets
        .split_first()
        .expect("an entry has a slot for its parent");
    let seat = Seat {
        at: along(parent_at, slot.angle, length),
        bisector: slot.angle + 180.0 - *parent_offset,
        offsets: kept.to_vec(),
    };
    place(prep, node, frame, seat, slot.turn)
}

/// The placement of `node` as a free root: its entry at the origin, with its exterior bisector at
/// 0 degrees.
#[must_use]
pub(super) fn root_placement(
    prep: &Preparation,
    node: &SystemNode,
    frame: &SystemFrame,
) -> SystemPlacement {
    let count = entry_member(node).children.len();
    let seat = Seat {
        at: Coord::ORIGIN,
        bisector: 0.0,
        offsets: wedge_offsets(frame.sectors[&node.entry].width, count, 1),
    };
    place(prep, node, frame, seat, 1)
}

impl SystemNode {
    /// Assembles the unit from its parts. The height and size come from its members' child units.
    fn new(
        system: usize,
        entry: AtomId,
        members: Vec<Member>,
        codes: BTreeMap<AtomId, String>,
        code: String,
    ) -> Self {
        let mut height = 0;
        let mut size = members.len();
        for child in members.iter().flat_map(|member| &member.children) {
            height = height.max(child.height() + 1);
            size += child.size();
        }
        Self {
            system,
            entry,
            members,
            codes,
            height,
            size,
            code,
        }
    }
}

/// Places every member of `node` by the rigid motion that takes the entry to `seat`. The entry
/// keeps the offsets of `seat`, and every other member takes the offsets of its own sector.
fn place(
    prep: &Preparation,
    node: &SystemNode,
    frame: &SystemFrame,
    seat: Seat,
    turn: i8,
) -> SystemPlacement {
    let sign = if mirrored(prep, node, frame) {
        -1.0
    } else {
        1.0
    };
    let motion = Motion::new(frame, sign, node.entry, &seat);
    let mut positions: Vec<Coord> = Vec::with_capacity(node.members.len());
    let mut slots: Vec<Vec<Slot>> = Vec::with_capacity(node.members.len());
    for member in &node.members {
        if member.atom == node.entry {
            debug_assert_eq!(
                seat.offsets.len(),
                member.children.len(),
                "the entry takes one slot for each child unit it keeps"
            );
            positions.push(seat.at);
            slots.push(
                seat.offsets
                    .iter()
                    .map(|&offset| exterior_slot(seat.bisector, offset, turn))
                    .collect(),
            );
        } else {
            let bisector = motion.bisector(frame, member.atom);
            let width = frame.sectors[&member.atom].width;
            slots.push(
                wedge_offsets(width, member.children.len(), turn)
                    .into_iter()
                    .map(|offset| exterior_slot(bisector, offset, turn))
                    .collect(),
            );
            positions.push(motion.point(frame.local[&member.atom]));
        }
    }
    SystemPlacement { positions, slots }
}

/// A rigid motion of a placed system: a reflection in the x axis of the local frame when `sign` is
/// -1, then a rotation, then a translation that takes the entry's local point to the seat.
struct Motion {
    sign: f64,
    /// The entry's local point after the reflection.
    entry_local: Coord,
    /// The world position of the entry.
    at: Coord,
    /// The rotation, in degrees.
    rotation: f64,
    /// The unit vector of the rotation.
    step: Coord,
}

impl Motion {
    /// The motion that takes the entry to `seat.at` and its exterior bisector to `seat.bisector`.
    fn new(frame: &SystemFrame, sign: f64, entry: AtomId, seat: &Seat) -> Self {
        let rotation = seat.bisector - sign * frame.sectors[&entry].bisector;
        Self {
            sign,
            entry_local: reflect(frame.local[&entry], sign),
            at: seat.at,
            rotation,
            step: unit(rotation),
        }
    }

    /// The world position of the local point `local`.
    fn point(&self, local: Coord) -> Coord {
        let reflected = reflect(local, self.sign);
        let dx = reflected.x - self.entry_local.x;
        let dy = reflected.y - self.entry_local.y;
        Coord {
            x: self.at.x + self.step.x * dx - self.step.y * dy,
            y: self.at.y + self.step.y * dx + self.step.x * dy,
        }
    }

    /// The world direction of the exterior bisector of `atom`, in degrees.
    fn bisector(&self, frame: &SystemFrame, atom: AtomId) -> f64 {
        self.rotation + self.sign * frame.sectors[&atom].bisector
    }
}

/// The local point `local` reflected in the x axis when `sign` is -1.
#[must_use]
fn reflect(local: Coord, sign: f64) -> Coord {
    Coord {
        x: local.x,
        y: sign * local.y,
    }
}

/// Whether `node` is placed mirrored: the embedding code of the mirror image is smaller than that
/// of the frame. A tie keeps the frame. See policy 3.
#[must_use]
fn mirrored(prep: &Preparation, node: &SystemNode, frame: &SystemFrame) -> bool {
    embedding_code(prep, node, frame, -1.0) < embedding_code(prep, node, frame, 1.0)
}

/// The embedding code of `node` drawn with the reflection `sign`. See policy 3.
#[must_use]
fn embedding_code(prep: &Preparation, node: &SystemNode, frame: &SystemFrame, sign: f64) -> String {
    let turned = |from: AtomId, to: AtomId| sign * bearing(frame.local[&from], frame.local[&to]);
    let mut number: BTreeMap<AtomId, usize> = BTreeMap::from([(node.entry, 0)]);
    let mut queue: VecDeque<(AtomId, Option<AtomId>)> = VecDeque::from([(node.entry, None)]);
    let mut segments: Vec<String> = Vec::with_capacity(node.members.len());
    while let Some((atom, found_from)) = queue.pop_front() {
        let reference = match found_from {
            Some(parent) => turned(atom, parent),
            None => sign * frame.sectors[&atom].bisector,
        };
        let mut listed: Vec<(f64, AtomId, BondId)> = system_neighbours(prep, node.system, atom)
            .iter()
            .map(|&(other, bond)| (normalized(turned(atom, other) - reference), other, bond))
            .collect();
        listed.sort_by(|left, right| left.0.total_cmp(&right.0).then(left.1.cmp(&right.1)));
        let mut entries: Vec<String> = Vec::with_capacity(listed.len());
        for (_, other, bond) in listed {
            let next = number.len();
            let index = *number.entry(other).or_insert_with(|| {
                queue.push_back((other, Some(atom)));
                next
            });
            entries.push(format!("{index}:{}", code_from(prep, bond, atom)));
        }
        segments.push(format!("{}[{}]", node.codes[&atom], entries.join(",")));
    }
    segments.concat()
}

/// The members of `system`, ascending, each with the child units that hang from it, and the member
/// code of each. `parent` is the atom that the system is entered from. It is never a child, so a
/// free root passes `None`.
#[must_use]
fn members_of(
    prep: &Preparation,
    system: usize,
    parent: Option<AtomId>,
) -> (Vec<Member>, BTreeMap<AtomId, String>) {
    // `system` came from `fused_of`, so it indexes `fused`.
    let atoms = &prep.fused[system].atoms;
    let mut members = Vec::with_capacity(atoms.len());
    let mut codes = BTreeMap::new();
    for &atom in atoms {
        let (children, code) = child_units(prep, atom, "", |other| {
            prep.fused_of.get(&other) == Some(&system) || Some(other) == parent
        });
        codes.insert(atom, code);
        members.push(Member { atom, children });
    }
    (members, codes)
}

/// The position in `Preparation::fused` of the system that holds `atom`, which must be a member.
fn system_of(prep: &Preparation, atom: AtomId) -> usize {
    prep.fused_of
        .get(&atom)
        .copied()
        .expect("the caller names a member of a fused system")
}

/// The neighbours of `atom` within its fused system, with the bonds that join them, ascending by
/// neighbour. Empty for an atom that is not a member.
fn system_neighbours(prep: &Preparation, system: usize, atom: AtomId) -> &[(AtomId, BondId)] {
    prep.fused
        .get(system)
        .and_then(|fused| fused.neighbours.get(&atom))
        .map_or(&[], Vec::as_slice)
}

/// The number of system bonds from `entry` to each member, by a breadth-first search.
#[must_use]
fn depths_from(prep: &Preparation, system: usize, entry: AtomId) -> BTreeMap<AtomId, usize> {
    let mut depths: BTreeMap<AtomId, usize> = BTreeMap::from([(entry, 0)]);
    let mut queue: VecDeque<AtomId> = VecDeque::from([entry]);
    while let Some(atom) = queue.pop_front() {
        let depth = depths[&atom];
        for &(other, _) in system_neighbours(prep, system, atom) {
            if let Entry::Vacant(slot) = depths.entry(other) {
                slot.insert(depth + 1);
                queue.push_back(other);
            }
        }
    }
    depths
}

/// The unit code of `system` when it is entered at `entry` by the bond code `order`. See policy 1.
#[must_use]
fn system_code(
    prep: &Preparation,
    system: usize,
    codes: &BTreeMap<AtomId, String>,
    entry: AtomId,
    order: &str,
) -> String {
    // The search reaches every member, because a ring system is connected through its shared bonds.
    let depths = depths_from(prep, system, entry);
    let mut tokens: Vec<String> = codes
        .iter()
        .map(|(&atom, code)| {
            let degree = system_neighbours(prep, system, atom).len();
            format!("{},{degree}{code}", depths[&atom])
        })
        .collect();
    let mut edges: Vec<String> = Vec::new();
    for &atom in codes.keys() {
        for &(other, bond) in system_neighbours(prep, system, atom) {
            if atom < other {
                let forward = bond_token(prep, &depths, codes, bond, atom, other);
                let backward = bond_token(prep, &depths, codes, bond, other, atom);
                edges.push(forward.min(backward));
            }
        }
    }
    tokens.sort_unstable();
    edges.sort_unstable();
    format!("{{#{order};{};;{}}}", tokens.join("/"), edges.join("/"))
}

/// The token of `bond` read from `from` towards `to`: each end's depth and member code, and the
/// bond code as `from` states it. See policy 1.
#[must_use]
fn bond_token(
    prep: &Preparation,
    depths: &BTreeMap<AtomId, usize>,
    codes: &BTreeMap<AtomId, String>,
    bond: BondId,
    from: AtomId,
    to: AtomId,
) -> String {
    format!(
        "{},{}~{}~{},{}",
        depths[&from],
        codes[&from],
        code_from(prep, bond, from),
        depths[&to],
        codes[&to]
    )
}

/// The member of `node` that is its entry.
fn entry_member(node: &SystemNode) -> &Member {
    node.members
        .iter()
        .find(|member| member.atom == node.entry)
        .expect("the entry is one of the members")
}
