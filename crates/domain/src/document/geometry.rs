//! Geometry basis rules: the add-time checks of a new geometry object, the restore checks of
//! stored ones, the references a basis holds, and the live evaluation entry point.

mod evaluate;

use std::collections::{BTreeMap, BTreeSet};

use super::{Content, Document, EditError, ObjectId, PositionKey};
use crate::scene::{
    Geometry, GeometryBasis, GeometryEvaluation, GeometryKind, MAX_GEOMETRY_DEPTH, ObjectKind,
    ReferenceTarget, SceneObject, SceneReference,
};

impl Content {
    /// Checks a new geometry object's basis against the scene, after [`Geometry::validate`]:
    /// every entry must exist, each geometry entry must have a role the kind allows, the chain
    /// must be at most [`MAX_GEOMETRY_DEPTH`] deep, and a plane, or a normal's plane, must rest on
    /// atoms with stored 3D coordinates in one instance.
    ///
    /// # Errors
    /// Returns `GeometryInvalid` for a missing entry, a wrong role or a chain that is too deep,
    /// `GeometryNeeds3d` for a plane atom without stored coordinates, and `GeometryMixedInstances`
    /// for plane atoms in more than one instance.
    pub(super) fn check_geometry_bases(&self, geometry: &Geometry) -> Result<(), EditError> {
        if geometry
            .basis
            .iter()
            .any(|entry| self.dangling_basis_target(*entry).is_some())
        {
            return Err(EditError::GeometryInvalid);
        }
        self.check_geometry_roles(geometry)?;
        let mut memo = BTreeMap::new();
        let mut depth = 1;
        for entry in &geometry.basis {
            if let GeometryBasis::Object(id) = *entry {
                depth = depth.max(1 + self.geometry_depth(id, 2, &mut memo)?);
            }
        }
        if depth > MAX_GEOMETRY_DEPTH {
            return Err(EditError::GeometryInvalid);
        }
        if matches!(
            geometry.geometry,
            GeometryKind::Plane | GeometryKind::Normal
        ) {
            self.check_plane_placements(geometry)?;
        }
        Ok(())
    }

    /// The reference that names the first basis entry that no longer resolves, if any: an atom
    /// placement whose instance is gone or is not an instance, an atom that is gone, or a geometry
    /// object that is gone or is not a geometry object. Deleting such a target is refused, and a
    /// restored state that holds one is rejected.
    pub(super) fn invalid_geometry_basis(&self) -> Option<SceneReference> {
        for (id, object) in &self.scene.objects {
            let SceneObject::Geometry(geometry) = object else {
                continue;
            };
            for entry in &geometry.basis {
                if let Some(target) = self.dangling_basis_target(*entry) {
                    return Some(SceneReference {
                        source: *id,
                        target,
                    });
                }
            }
        }
        None
    }

    /// Checks every stored geometry object on restore or replay: the roles of its basis and its
    /// chain depth. The add-time rules for stored 3D coordinates and instances are not repeated,
    /// because clearing a basis atom's coordinates is a state, not an invalid object.
    pub(super) fn validate_geometry(&self) -> Result<(), EditError> {
        let mut memo = BTreeMap::new();
        for (id, object) in &self.scene.objects {
            let SceneObject::Geometry(geometry) = object else {
                continue;
            };
            self.check_geometry_roles(geometry)?;
            if self.geometry_depth(*id, 1, &mut memo)? > MAX_GEOMETRY_DEPTH {
                return Err(EditError::GeometryInvalid);
            }
        }
        Ok(())
    }

    /// Each geometry object in a basis must be a point, except that the plane of a normal must be
    /// a plane. A line is never a basis.
    fn check_geometry_roles(&self, geometry: &Geometry) -> Result<(), EditError> {
        for (index, entry) in geometry.basis.iter().enumerate() {
            let GeometryBasis::Object(id) = *entry else {
                continue;
            };
            let kind = self.geometry_at(id)?.geometry;
            let allowed = if geometry.geometry == GeometryKind::Normal && index == 1 {
                kind == GeometryKind::Plane
            } else {
                kind.is_point()
            };
            if !allowed {
                return Err(EditError::GeometryInvalid);
            }
        }
        Ok(())
    }

    /// The depth of geometry object `id`, which sits at `level` of a chain that starts at 1: 1 for
    /// an object that rests only on atoms, otherwise one more than the deepest object it rests on.
    /// Past [`MAX_GEOMETRY_DEPTH`] the search fails, which also stops a cycle. A memoized depth is
    /// exact but is not checked against the level it is reached at, so a caller compares the depth
    /// it returns with [`MAX_GEOMETRY_DEPTH`].
    fn geometry_depth(
        &self,
        id: ObjectId,
        level: usize,
        memo: &mut BTreeMap<ObjectId, usize>,
    ) -> Result<usize, EditError> {
        if level > MAX_GEOMETRY_DEPTH {
            return Err(EditError::GeometryInvalid);
        }
        if let Some(&depth) = memo.get(&id) {
            return Ok(depth);
        }
        let geometry = self.geometry_at(id)?;
        let mut deepest = 0;
        for entry in &geometry.basis {
            if let GeometryBasis::Object(child) = *entry {
                deepest = deepest.max(self.geometry_depth(child, level + 1, memo)?);
            }
        }
        let depth = deepest + 1;
        memo.insert(id, depth);
        Ok(depth)
    }

    /// The geometry object `id`, or `GeometryInvalid` when it is missing or another kind.
    fn geometry_at(&self, id: ObjectId) -> Result<&Geometry, EditError> {
        match self.scene.objects.get(&id) {
            Some(SceneObject::Geometry(geometry)) => Ok(geometry),
            _ => Err(EditError::GeometryInvalid),
        }
    }

    /// Checks the atoms that a plane rests on, or a normal's plane and point: each atom of the
    /// plane needs stored 3D coordinates, and the atoms of the plane and of a normal's point must
    /// lie in one scene instance.
    fn check_plane_placements(&self, geometry: &Geometry) -> Result<(), EditError> {
        let (point, plane): (&[GeometryBasis], &[GeometryBasis]) = match geometry.geometry {
            GeometryKind::Normal => geometry
                .basis
                .split_at_checked(1)
                .ok_or(EditError::GeometryInvalid)?,
            _ => (&[], &geometry.basis),
        };
        let mut placements = BTreeSet::new();
        let mut seen = BTreeSet::new();
        self.transitive_placements(plane, &mut placements, &mut seen)?;
        if placements
            .iter()
            .any(|key| !self.coordinates_3d.contains_key(key))
        {
            return Err(EditError::GeometryNeeds3d);
        }
        self.transitive_placements(point, &mut placements, &mut seen)?;
        let instances: BTreeSet<ObjectId> = placements.iter().map(|key| key.instance).collect();
        if instances.len() > 1 {
            return Err(EditError::GeometryMixedInstances);
        }
        Ok(())
    }

    /// Adds the atom placements that `basis` rests on, directly or through geometry objects.
    /// `seen` holds the geometry objects already entered, so each is entered once.
    pub(super) fn transitive_placements(
        &self,
        basis: &[GeometryBasis],
        placements: &mut BTreeSet<PositionKey>,
        seen: &mut BTreeSet<ObjectId>,
    ) -> Result<(), EditError> {
        for entry in basis {
            match *entry {
                GeometryBasis::Atom(key) => {
                    placements.insert(key);
                }
                GeometryBasis::Object(id) => {
                    if seen.insert(id) {
                        let object = self.geometry_at(id)?;
                        self.transitive_placements(&object.basis, placements, seen)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The target of a basis entry that no longer resolves, or `None` when it resolves.
    fn dangling_basis_target(&self, entry: GeometryBasis) -> Option<ReferenceTarget> {
        match entry {
            GeometryBasis::Atom(key) => {
                if !matches!(
                    self.scene.objects.get(&key.instance),
                    Some(SceneObject::Instance)
                ) {
                    Some(ReferenceTarget::Object(key.instance))
                } else if !self.atoms.contains_key(&key.atom) {
                    Some(ReferenceTarget::Atom(key.atom))
                } else {
                    None
                }
            }
            GeometryBasis::Object(id) => {
                let is_geometry =
                    matches!(self.scene.objects.get(&id), Some(SceneObject::Geometry(_)));
                (!is_geometry).then_some(ReferenceTarget::Object(id))
            }
        }
    }
}

impl Document {
    /// Live 2D and 3D evaluation of the geometry objects, in drawing order; nothing is stored.
    /// `objects` limits the result to the named objects, each of which must be a geometry object.
    ///
    /// # Errors
    /// Returns `UnknownObject` for a named object that does not exist, and `ObjectKindMismatch`
    /// for a named object that is not a geometry object.
    pub fn geometry_evaluations(
        &self,
        objects: Option<&BTreeSet<ObjectId>>,
    ) -> Result<Vec<GeometryEvaluation>, EditError> {
        if let Some(named) = objects {
            for id in named {
                self.content.scene.require(*id, ObjectKind::Geometry)?;
            }
        }
        let mut ids = Vec::new();
        for (id, _) in self.content.scene.depth_first() {
            let is_geometry = matches!(
                self.content.scene.objects.get(&id),
                Some(SceneObject::Geometry(_))
            );
            if is_geometry && objects.is_none_or(|named| named.contains(&id)) {
                ids.push(id);
            }
        }
        Ok(evaluate::evaluate(&self.content, &ids))
    }
}
