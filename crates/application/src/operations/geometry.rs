//! Read-only resolution of live geometry and measurement evaluations (`document.geometry_inspect`).

use std::collections::BTreeSet;

use chemifree_domain::document::ObjectId;
use chemifree_domain::scene::{
    GEOMETRY_MODEL_ID, GeometryEvaluation, GeometryValue, MeasurementEvaluation, MeasurementSpace,
    MeasurementUnit, SpaceEvaluation,
};
use serde::Deserialize;

use super::*;
use crate::contract::{GeometryKindDto, MeasurementKindDto};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GeometryInspectParameters {
    document_id: String,
    #[serde(default)]
    objects: Option<Vec<String>>,
}

/// The space a view reports. 2D values are in scene points and drop `z`; 3D values are in
/// angstrom and keep it.
#[derive(Clone, Copy)]
enum Space {
    TwoD,
    ThreeD,
}

/// A point in points (2D) or angstrom (3D). `z` is present only for 3D points.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GeometryPointView {
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
}

impl GeometryPointView {
    fn new(point: [f64; 3], space: Space) -> Self {
        let [x, y, z] = point;
        Self {
            x,
            y,
            z: match space {
                Space::TwoD => None,
                Space::ThreeD => Some(z),
            },
        }
    }
}

/// A derived value. A line and a normal are a `Ray`: an origin and a direction. A plane is an
/// origin and a normal.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum GeometryValueView {
    Point(GeometryPointView),
    Ray {
        origin: GeometryPointView,
        direction: GeometryPointView,
    },
    Plane {
        origin: GeometryPointView,
        normal: GeometryPointView,
    },
}

impl GeometryValueView {
    fn new(value: GeometryValue, space: Space) -> Self {
        match value {
            GeometryValue::Point(point) => Self::Point(GeometryPointView::new(point, space)),
            GeometryValue::Line { origin, direction }
            | GeometryValue::Normal { origin, direction } => Self::Ray {
                origin: GeometryPointView::new(origin, space),
                direction: GeometryPointView::new(direction, space),
            },
            GeometryValue::Plane { origin, normal } => Self::Plane {
                origin: GeometryPointView::new(origin, space),
                normal: GeometryPointView::new(normal, space),
            },
        }
    }
}

/// One space's state and, only in state `ok`, its value.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GeometrySpaceView {
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<GeometryValueView>,
}

impl GeometrySpaceView {
    fn new(evaluation: SpaceEvaluation, space: Space) -> Self {
        Self {
            state: evaluation.state.code(),
            value: evaluation
                .value
                .map(|value| GeometryValueView::new(value, space)),
        }
    }
}

/// One geometry object's live evaluation: `d2` in scene points, `d3` in angstrom.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GeometryInspectionItem {
    pub id: String,
    pub geometry: GeometryKindDto,
    pub d2: GeometrySpaceView,
    pub d3: GeometrySpaceView,
}

impl From<&GeometryEvaluation> for GeometryInspectionItem {
    fn from(evaluation: &GeometryEvaluation) -> Self {
        Self {
            id: evaluation.object.to_string(),
            geometry: evaluation.geometry.into(),
            d2: GeometrySpaceView::new(evaluation.d2, Space::TwoD),
            d3: GeometrySpaceView::new(evaluation.d3, Space::ThreeD),
        }
    }
}

/// One space of a measurement: its state, its unrounded value only in state `ok`, and its unit,
/// which follows the kind and is always present.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MeasurementSpaceView {
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    pub unit: &'static str,
}

impl MeasurementSpaceView {
    fn new(space: MeasurementSpace, unit: MeasurementUnit) -> Self {
        Self {
            state: space.state.code(),
            value: space.value,
            unit: unit.code(),
        }
    }
}

/// One measurement's live evaluation: `d2` from scene positions, `d3` from stored coordinates;
/// distances are in angstrom and angles in degrees.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MeasurementInspectionItem {
    pub id: String,
    /// Always `"measurement"`, the kind of the scene object.
    pub kind: &'static str,
    pub measurement: MeasurementKindDto,
    pub d2: MeasurementSpaceView,
    pub d3: MeasurementSpaceView,
}

impl From<&MeasurementEvaluation> for MeasurementInspectionItem {
    fn from(evaluation: &MeasurementEvaluation) -> Self {
        let unit = evaluation.measurement.unit();
        Self {
            id: evaluation.object.to_string(),
            kind: "measurement",
            measurement: evaluation.measurement.into(),
            d2: MeasurementSpaceView::new(evaluation.d2, unit),
            d3: MeasurementSpaceView::new(evaluation.d3, unit),
        }
    }
}

/// The evaluated geometry objects and measurements, each list in drawing order, at the exact
/// snapshot they were computed from. Nothing is stored; no revision, history, selection or dirty
/// state changes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GeometryInspectionResult {
    pub snapshot: DocumentResult,
    pub objects: Vec<GeometryInspectionItem>,
    /// Always present; empty when no measurement is evaluated.
    pub measurements: Vec<MeasurementInspectionItem>,
}

/// Parses the optional `objects` filter: each entry is a scene object identifier (a geometry
/// object or a measurement), listed once.
fn geometry_filter(ids: &[String]) -> Result<BTreeSet<ObjectId>, String> {
    let mut objects = BTreeSet::new();
    for id in ids {
        let object = crate::contract::instance_id(id)?;
        if !objects.insert(object) {
            return Err(format!("{id:?} is listed more than once"));
        }
    }
    Ok(objects)
}

impl<C: CapabilityCatalog, R: DocumentRepository> Application<C, R> {
    /// Live evaluation at one exact snapshot. The reply names the geometry model and stores
    /// nothing.
    pub(super) fn resolve_geometry_inspect(
        &self,
        known: &Known,
        parameters: GeometryInspectParameters,
    ) -> OperationResponse {
        let objects = match parameters
            .objects
            .as_deref()
            .map(geometry_filter)
            .transpose()
        {
            Ok(objects) => objects,
            Err(message) => {
                return known.invalid(diagnostic("invalid_request", message, Map::new()));
            }
        };
        let (snapshot, evaluations, measurements) = match self
            .documents
            .geometry_and_measurement_inspection(&parameters.document_id, objects.as_ref())
        {
            Ok(captured) => captured,
            Err(error) => {
                return known.reply(
                    Outcome::Error,
                    error.current_revision,
                    None,
                    vec![failure(&error)],
                );
            }
        };
        let revision = snapshot.document.revision;
        let items: Vec<GeometryInspectionItem> = evaluations
            .iter()
            .map(GeometryInspectionItem::from)
            .collect();
        let measurement_items: Vec<MeasurementInspectionItem> = measurements
            .iter()
            .map(MeasurementInspectionItem::from)
            .collect();
        let mut reply = known.reply(
            Outcome::Ok,
            Some(revision),
            Some(OperationResult::GeometryInspection(Box::new(
                GeometryInspectionResult {
                    snapshot: snapshot.into(),
                    objects: items,
                    measurements: measurement_items,
                },
            ))),
            Vec::new(),
        );
        reply.model_id = Some(GEOMETRY_MODEL_ID.into());
        reply
    }
}
