//! Codecs for scene objects (captions, graphics, images), references, selection and
//! fragment displays.

use std::collections::BTreeSet;

use chemifree_domain::document::{
    AtomId, FragmentDisplay, FragmentDisplayRun, MOLECULE_ID, PAGE_ID, PositionKey,
};
use chemifree_domain::image::{
    Image, ImageOrientation, ImageSize, MAX_CURRENT_IMAGE_PIXELS, MAX_HISTORY_IMAGE_PIXELS,
    PngCache,
};
use chemifree_domain::scene::arrow::{Head, Variant};
use chemifree_domain::scene::{
    ArrowStyle, Caption, CaptionAlignment, CaptionRun, CaptionScript, CaptionStyle, CaptionWeight,
    Geometry, GeometryBasis, GeometryKind, Graphic, GraphicDash, GraphicShape, GraphicStyle,
    LabelOffset, Measurement, MeasurementKind, Orbital, OrbitalFill, OrbitalKind, ReferenceTarget,
    SceneObject, SceneReference, Selection, Symbol, SymbolKind,
};

use super::graph::{atom_id, bond_id, instance_id, parents, point, stored_point};
use super::records::StoredPoint;
use super::scene::{
    SceneState, StoredArrow, StoredArrowHead, StoredArrowVariant, StoredAtomBasis,
    StoredCaptionAlignment, StoredCaptionRun, StoredCaptionScript, StoredCaptionStyle,
    StoredCaptionWeight, StoredDash, StoredFragmentDisplayRun, StoredFragmentDisplayState,
    StoredGeometryBasis, StoredGeometryKind, StoredImageOrientation, StoredLabelOffset,
    StoredMeasurementKind, StoredObjectBasis, StoredOrbitalFill, StoredOrbitalKind,
    StoredReference, StoredReferenceTarget, StoredSelection, StoredShape, StoredStyle,
    StoredSymbolKind,
};

pub(super) fn stored_fragment_display(display: &FragmentDisplay) -> StoredFragmentDisplayState {
    StoredFragmentDisplayState {
        members: display.members.iter().map(ToString::to_string).collect(),
        text: None,
        runs: Some(
            display
                .runs
                .iter()
                .map(|run| StoredFragmentDisplayRun {
                    text: run.text.clone(),
                    script: match run.script {
                        CaptionScript::Baseline => StoredCaptionScript::Baseline,
                        CaptionScript::Subscript => StoredCaptionScript::Subscript,
                        CaptionScript::Superscript => StoredCaptionScript::Superscript,
                    },
                })
                .collect(),
        ),
    }
}

pub(super) fn read_fragment_display(
    display: StoredFragmentDisplayState,
) -> Result<FragmentDisplay, String> {
    let mut members: Vec<AtomId> = display
        .members
        .iter()
        .map(|id| atom_id(id))
        .collect::<Result<_, _>>()?;
    // Lists may arrive in any order. Sorting preserves duplicates for domain rejection
    // and makes current/history sides compare by the same canonical representation.
    members.sort_unstable();
    match (display.text, display.runs) {
        (Some(text), None) => Ok(FragmentDisplay::plain(members, text)),
        (None, Some(runs)) => Ok(FragmentDisplay {
            members,
            runs: runs
                .into_iter()
                .map(|run| FragmentDisplayRun {
                    text: run.text,
                    script: match run.script {
                        StoredCaptionScript::Baseline => CaptionScript::Baseline,
                        StoredCaptionScript::Subscript => CaptionScript::Subscript,
                        StoredCaptionScript::Superscript => CaptionScript::Superscript,
                    },
                })
                .collect(),
        }),
        _ => Err(
            "Fragment display requires exactly one version-appropriate text representation.".into(),
        ),
    }
}

pub(super) fn stored_scene_state(object: &SceneObject) -> SceneState {
    match object {
        SceneObject::Caption(caption) => SceneState::Caption {
            alignment: Some(match caption.alignment {
                CaptionAlignment::Left => StoredCaptionAlignment::Left,
                CaptionAlignment::Center => StoredCaptionAlignment::Center,
                CaptionAlignment::Right => StoredCaptionAlignment::Right,
            }),
            anchor: stored_point(&caption.anchor),
            runs: caption
                .runs
                .iter()
                .map(|run| StoredCaptionRun {
                    shadow: run.shadow,
                    outline: run.outline,
                    underline: run.underline,
                    color: run.color.clone(),
                    size_pt: run.size_pt,
                    font: run.font.map(Into::into),
                    text: run.text.clone(),
                    style: Some(match run.style {
                        CaptionStyle::Normal => StoredCaptionStyle::Normal,
                        CaptionStyle::Italic => StoredCaptionStyle::Italic,
                    }),
                    weight: Some(match run.weight {
                        CaptionWeight::Normal => StoredCaptionWeight::Normal,
                        CaptionWeight::Bold => StoredCaptionWeight::Bold,
                    }),
                    script: match run.script {
                        CaptionScript::Baseline => StoredCaptionScript::Baseline,
                        CaptionScript::Subscript => StoredCaptionScript::Subscript,
                        CaptionScript::Superscript => StoredCaptionScript::Superscript,
                    },
                })
                .collect(),
        },
        SceneObject::Instance => SceneState::Instance {
            molecule: MOLECULE_ID.to_owned(),
        },
        SceneObject::Group { children } => SceneState::Group {
            children: children.iter().map(ToString::to_string).collect(),
        },
        SceneObject::Image(image) => SceneState::Image {
            mime_type: "image/png".into(),
            data_base64: image.asset.data_base64().into(),
            origin: stored_point(&image.origin),
            size_pt: StoredPoint {
                x: image.size_pt.x(),
                y: image.size_pt.y(),
            },
            orientation: Some(StoredImageOrientation {
                quarter_turns: image.orientation.quarter_turns,
                reflected: image.orientation.reflected,
            }),
            crop: image.crop.map(Into::into),
        },
        SceneObject::Graphic(graphic) => SceneState::Graphic {
            line_width_pt: graphic.line_width_pt,
            arrow: graphic.arrow.map(stored_arrow),
            style: graphic.style.clone().map(stored_style),
            shape: match graphic.shape {
                GraphicShape::Line => StoredShape::Line,
                GraphicShape::Rectangle => StoredShape::Rectangle,
                GraphicShape::Ellipse => StoredShape::Ellipse,
                GraphicShape::Arrow => StoredShape::Arrow,
                GraphicShape::Polygon => StoredShape::Polygon,
                GraphicShape::Spline => StoredShape::Spline,
            },
            points: graphic.points.iter().map(stored_point).collect(),
        },
        SceneObject::Symbol(symbol) => SceneState::Symbol {
            symbol: stored_symbol_kind(symbol.symbol),
            position: stored_point(&symbol.position),
            angle_deg: symbol.angle_deg,
            color: symbol.color.clone(),
        },
        SceneObject::Orbital(orbital) => SceneState::Orbital {
            orbital: stored_orbital_kind(orbital.orbital),
            position: stored_point(&orbital.position),
            size: orbital.size,
            angle_deg: orbital.angle_deg,
            fill: stored_orbital_fill(orbital.fill),
            color: orbital.color.clone(),
        },
        SceneObject::Geometry(geometry) => SceneState::Geometry {
            geometry: stored_geometry_kind(geometry.geometry),
            basis: geometry
                .basis
                .iter()
                .map(|entry| stored_geometry_basis(*entry))
                .collect(),
            value: geometry.value,
            color: geometry.color.clone(),
        },
        SceneObject::Measurement(measurement) => SceneState::Measurement {
            measurement: stored_measurement_kind(measurement.measurement),
            basis: measurement
                .basis
                .iter()
                .map(|entry| stored_geometry_basis(*entry))
                .collect(),
            label_offset: StoredLabelOffset {
                dx: measurement.label_offset.dx,
                dy: measurement.label_offset.dy,
            },
            color: measurement.color.clone(),
        },
    }
}

pub(super) fn stored_reference(reference: &SceneReference) -> StoredReference {
    let target = match reference.target {
        ReferenceTarget::Object(id) => StoredReferenceTarget::Object { id: id.to_string() },
        ReferenceTarget::Atom(id) => StoredReferenceTarget::Atom { id: id.to_string() },
        ReferenceTarget::Bond(id) => StoredReferenceTarget::Bond { id: id.to_string() },
    };
    StoredReference {
        source: reference.source.to_string(),
        target,
    }
}

pub(super) fn read_reference(reference: StoredReference) -> Result<SceneReference, String> {
    let target = match reference.target {
        StoredReferenceTarget::Object { id } => ReferenceTarget::Object(instance_id(&id)?),
        StoredReferenceTarget::Atom { id } => ReferenceTarget::Atom(atom_id(&id)?),
        StoredReferenceTarget::Bond { id } => ReferenceTarget::Bond(bond_id(&id)?),
    };
    Ok(SceneReference {
        source: instance_id(&reference.source)?,
        target,
    })
}

pub(super) fn read_scene_state(
    object: SceneState,
    image_cache: &mut PngCache,
) -> Result<SceneObject, String> {
    Ok(match object {
        SceneState::Caption {
            alignment,
            anchor,
            runs,
        } => {
            let caption = Caption {
                alignment: match alignment.unwrap_or(StoredCaptionAlignment::Left) {
                    StoredCaptionAlignment::Left => CaptionAlignment::Left,
                    StoredCaptionAlignment::Center => CaptionAlignment::Center,
                    StoredCaptionAlignment::Right => CaptionAlignment::Right,
                },
                anchor: point(anchor.x, anchor.y)?,
                runs: runs
                    .into_iter()
                    .map(|run| CaptionRun {
                        shadow: run.shadow,
                        outline: run.outline,
                        underline: run.underline,
                        color: run.color,
                        size_pt: run.size_pt,
                        font: run.font.map(Into::into),
                        text: run.text,
                        style: match run.style.unwrap_or(StoredCaptionStyle::Normal) {
                            StoredCaptionStyle::Normal => CaptionStyle::Normal,
                            StoredCaptionStyle::Italic => CaptionStyle::Italic,
                        },
                        weight: match run.weight.unwrap_or(StoredCaptionWeight::Normal) {
                            StoredCaptionWeight::Normal => CaptionWeight::Normal,
                            StoredCaptionWeight::Bold => CaptionWeight::Bold,
                        },
                        script: match run.script {
                            StoredCaptionScript::Baseline => CaptionScript::Baseline,
                            StoredCaptionScript::Subscript => CaptionScript::Subscript,
                            StoredCaptionScript::Superscript => CaptionScript::Superscript,
                        },
                    })
                    .collect(),
            };
            caption.validate().map_err(|cause| cause.to_string())?;
            SceneObject::Caption(caption)
        }
        SceneState::Instance { molecule } => {
            parents(PAGE_ID, &molecule)?;
            SceneObject::Instance
        }
        SceneState::Group { children } => SceneObject::Group {
            children: children
                .iter()
                .map(|id| instance_id(id))
                .collect::<Result<_, _>>()?,
        },
        SceneState::Image {
            mime_type,
            data_base64,
            origin,
            size_pt,
            orientation,
            crop,
        } => {
            if mime_type != "image/png" {
                return Err("Only embedded image/png is supported".into());
            }
            let asset = image_cache.decode(&data_base64, &crate::png_image::EmbeddedPngDecoder)?;
            if image_cache.live_pixels() > MAX_CURRENT_IMAGE_PIXELS + MAX_HISTORY_IMAGE_PIXELS {
                return Err(
                    "Incoming unique PNG assets exceed the native pixel validation budget".into(),
                );
            }
            let orientation =
                orientation.map_or(ImageOrientation::IDENTITY, |stored| ImageOrientation {
                    quarter_turns: stored.quarter_turns,
                    reflected: stored.reflected,
                });
            SceneObject::Image(
                Image::new(
                    asset,
                    point(origin.x, origin.y)?,
                    ImageSize::new(size_pt.x, size_pt.y).map_err(|e| e.to_string())?,
                )
                .and_then(|image| image.with_orientation(orientation))
                .and_then(|image| image.with_crop(crop.map(Into::into)))
                .map_err(|e| e.to_string())?,
            )
        }
        SceneState::Graphic {
            shape,
            points,
            line_width_pt,
            arrow,
            style,
        } => SceneObject::Graphic(Graphic {
            line_width_pt,
            arrow: arrow.map(read_arrow),
            style: style.map(read_style),
            shape: match shape {
                StoredShape::Line => GraphicShape::Line,
                StoredShape::Rectangle => GraphicShape::Rectangle,
                StoredShape::Ellipse => GraphicShape::Ellipse,
                StoredShape::Arrow => GraphicShape::Arrow,
                StoredShape::Polygon => GraphicShape::Polygon,
                StoredShape::Spline => GraphicShape::Spline,
            },
            points: points
                .into_iter()
                .map(|p| point(p.x, p.y))
                .collect::<Result<_, _>>()?,
        }),
        SceneState::Symbol {
            symbol,
            position,
            angle_deg,
            color,
        } => SceneObject::Symbol(Symbol {
            symbol: read_symbol_kind(symbol),
            position: point(position.x, position.y)?,
            angle_deg,
            color,
        }),
        SceneState::Orbital {
            orbital,
            position,
            size,
            angle_deg,
            fill,
            color,
        } => SceneObject::Orbital(Orbital {
            orbital: read_orbital_kind(orbital),
            position: point(position.x, position.y)?,
            size,
            angle_deg,
            fill: read_orbital_fill(fill),
            color,
        }),
        SceneState::Geometry {
            geometry,
            basis,
            value,
            color,
        } => SceneObject::Geometry(Geometry {
            geometry: read_geometry_kind(geometry),
            basis: basis
                .into_iter()
                .map(read_geometry_basis)
                .collect::<Result<_, _>>()?,
            value,
            color,
        }),
        SceneState::Measurement {
            measurement,
            basis,
            label_offset,
            color,
        } => SceneObject::Measurement(Measurement {
            measurement: read_measurement_kind(measurement),
            basis: basis
                .into_iter()
                .map(read_geometry_basis)
                .collect::<Result<_, _>>()?,
            label_offset: LabelOffset {
                dx: label_offset.dx,
                dy: label_offset.dy,
            },
            color,
        }),
    })
}

fn stored_arrow(arrow: ArrowStyle) -> StoredArrow {
    StoredArrow {
        start: stored_arrow_head(arrow.start),
        end: stored_arrow_head(arrow.end),
        variant: match arrow.variant {
            Variant::Single => StoredArrowVariant::Single,
            Variant::Equilibrium => StoredArrowVariant::Equilibrium,
            Variant::Retrosynthetic => StoredArrowVariant::Retrosynthetic,
            Variant::Resonance => StoredArrowVariant::Resonance,
        },
    }
}

fn stored_arrow_head(head: Head) -> StoredArrowHead {
    match head {
        Head::None => StoredArrowHead::None,
        Head::Full => StoredArrowHead::Full,
        Head::HalfLeft => StoredArrowHead::HalfLeft,
        Head::HalfRight => StoredArrowHead::HalfRight,
        Head::Open => StoredArrowHead::Open,
    }
}

fn read_arrow(arrow: StoredArrow) -> ArrowStyle {
    ArrowStyle {
        start: read_arrow_head(arrow.start),
        end: read_arrow_head(arrow.end),
        variant: match arrow.variant {
            StoredArrowVariant::Single => Variant::Single,
            StoredArrowVariant::Equilibrium => Variant::Equilibrium,
            StoredArrowVariant::Retrosynthetic => Variant::Retrosynthetic,
            StoredArrowVariant::Resonance => Variant::Resonance,
        },
    }
}

fn read_arrow_head(head: StoredArrowHead) -> Head {
    match head {
        StoredArrowHead::None => Head::None,
        StoredArrowHead::Full => Head::Full,
        StoredArrowHead::HalfLeft => Head::HalfLeft,
        StoredArrowHead::HalfRight => Head::HalfRight,
        StoredArrowHead::Open => Head::Open,
    }
}

fn stored_style(style: GraphicStyle) -> StoredStyle {
    StoredStyle {
        color: style.color,
        dash: match style.dash {
            GraphicDash::Solid => StoredDash::Solid,
            GraphicDash::Dashed => StoredDash::Dashed,
            GraphicDash::Dotted => StoredDash::Dotted,
        },
        fill: style.fill,
    }
}

/// Maps verbatim; `Document::restore` checks the colours, the fill scope and the non-default rule.
fn read_style(style: StoredStyle) -> GraphicStyle {
    GraphicStyle {
        color: style.color,
        dash: match style.dash {
            StoredDash::Solid => GraphicDash::Solid,
            StoredDash::Dashed => GraphicDash::Dashed,
            StoredDash::Dotted => GraphicDash::Dotted,
        },
        fill: style.fill,
    }
}

/// The glyph is stored under the `symbol` key; the object's own `kind` tag is `symbol`.
fn stored_symbol_kind(kind: SymbolKind) -> StoredSymbolKind {
    match kind {
        SymbolKind::Plus => StoredSymbolKind::Plus,
        SymbolKind::Minus => StoredSymbolKind::Minus,
        SymbolKind::CircledPlus => StoredSymbolKind::CircledPlus,
        SymbolKind::CircledMinus => StoredSymbolKind::CircledMinus,
        SymbolKind::Radical => StoredSymbolKind::Radical,
        SymbolKind::LonePair => StoredSymbolKind::LonePair,
        SymbolKind::Dagger => StoredSymbolKind::Dagger,
    }
}

fn read_symbol_kind(kind: StoredSymbolKind) -> SymbolKind {
    match kind {
        StoredSymbolKind::Plus => SymbolKind::Plus,
        StoredSymbolKind::Minus => SymbolKind::Minus,
        StoredSymbolKind::CircledPlus => SymbolKind::CircledPlus,
        StoredSymbolKind::CircledMinus => SymbolKind::CircledMinus,
        StoredSymbolKind::Radical => SymbolKind::Radical,
        StoredSymbolKind::LonePair => SymbolKind::LonePair,
        StoredSymbolKind::Dagger => SymbolKind::Dagger,
    }
}

/// The shape is stored under the `orbital` key; the object's own `kind` tag is `orbital`.
fn stored_orbital_kind(kind: OrbitalKind) -> StoredOrbitalKind {
    match kind {
        OrbitalKind::S => StoredOrbitalKind::S,
        OrbitalKind::Oval => StoredOrbitalKind::Oval,
        OrbitalKind::Lobe => StoredOrbitalKind::Lobe,
        OrbitalKind::P => StoredOrbitalKind::P,
        OrbitalKind::HybridPlus => StoredOrbitalKind::HybridPlus,
        OrbitalKind::HybridMinus => StoredOrbitalKind::HybridMinus,
        OrbitalKind::Dz2Plus => StoredOrbitalKind::Dz2Plus,
        OrbitalKind::Dz2Minus => StoredOrbitalKind::Dz2Minus,
        OrbitalKind::Dxy => StoredOrbitalKind::Dxy,
    }
}

fn read_orbital_kind(kind: StoredOrbitalKind) -> OrbitalKind {
    match kind {
        StoredOrbitalKind::S => OrbitalKind::S,
        StoredOrbitalKind::Oval => OrbitalKind::Oval,
        StoredOrbitalKind::Lobe => OrbitalKind::Lobe,
        StoredOrbitalKind::P => OrbitalKind::P,
        StoredOrbitalKind::HybridPlus => OrbitalKind::HybridPlus,
        StoredOrbitalKind::HybridMinus => OrbitalKind::HybridMinus,
        StoredOrbitalKind::Dz2Plus => OrbitalKind::Dz2Plus,
        StoredOrbitalKind::Dz2Minus => OrbitalKind::Dz2Minus,
        StoredOrbitalKind::Dxy => OrbitalKind::Dxy,
    }
}

fn stored_orbital_fill(fill: OrbitalFill) -> StoredOrbitalFill {
    match fill {
        OrbitalFill::Open => StoredOrbitalFill::Open,
        OrbitalFill::Filled => StoredOrbitalFill::Filled,
        OrbitalFill::Shaded => StoredOrbitalFill::Shaded,
    }
}

fn read_orbital_fill(fill: StoredOrbitalFill) -> OrbitalFill {
    match fill {
        StoredOrbitalFill::Open => OrbitalFill::Open,
        StoredOrbitalFill::Filled => OrbitalFill::Filled,
        StoredOrbitalFill::Shaded => OrbitalFill::Shaded,
    }
}

/// The kind is stored under the `geometry` key; the object's own `kind` tag is `geometry`.
fn stored_geometry_kind(kind: GeometryKind) -> StoredGeometryKind {
    match kind {
        GeometryKind::Centroid => StoredGeometryKind::Centroid,
        GeometryKind::PointAtDistance => StoredGeometryKind::PointAtDistance,
        GeometryKind::PointAtFraction => StoredGeometryKind::PointAtFraction,
        GeometryKind::Line => StoredGeometryKind::Line,
        GeometryKind::Plane => StoredGeometryKind::Plane,
        GeometryKind::Normal => StoredGeometryKind::Normal,
    }
}

fn read_geometry_kind(kind: StoredGeometryKind) -> GeometryKind {
    match kind {
        StoredGeometryKind::Centroid => GeometryKind::Centroid,
        StoredGeometryKind::PointAtDistance => GeometryKind::PointAtDistance,
        StoredGeometryKind::PointAtFraction => GeometryKind::PointAtFraction,
        StoredGeometryKind::Line => GeometryKind::Line,
        StoredGeometryKind::Plane => GeometryKind::Plane,
        StoredGeometryKind::Normal => GeometryKind::Normal,
    }
}

fn stored_geometry_basis(basis: GeometryBasis) -> StoredGeometryBasis {
    match basis {
        GeometryBasis::Atom(key) => StoredGeometryBasis::Atom(StoredAtomBasis {
            instance: key.instance.to_string(),
            atom: key.atom.to_string(),
        }),
        GeometryBasis::Object(id) => StoredGeometryBasis::Object(StoredObjectBasis {
            object: id.to_string(),
        }),
    }
}

/// Parses identifiers only; `Document::restore` checks what the basis means.
fn read_geometry_basis(basis: StoredGeometryBasis) -> Result<GeometryBasis, String> {
    Ok(match basis {
        StoredGeometryBasis::Atom(atom) => GeometryBasis::Atom(PositionKey {
            instance: instance_id(&atom.instance)?,
            atom: atom_id(&atom.atom)?,
        }),
        StoredGeometryBasis::Object(object) => GeometryBasis::Object(instance_id(&object.object)?),
    })
}

/// The kind is stored under the `measurement` key; the object's own `kind` tag is `measurement`.
fn stored_measurement_kind(kind: MeasurementKind) -> StoredMeasurementKind {
    match kind {
        MeasurementKind::Distance => StoredMeasurementKind::Distance,
        MeasurementKind::Angle => StoredMeasurementKind::Angle,
        MeasurementKind::Dihedral => StoredMeasurementKind::Dihedral,
    }
}

fn read_measurement_kind(kind: StoredMeasurementKind) -> MeasurementKind {
    match kind {
        StoredMeasurementKind::Distance => MeasurementKind::Distance,
        StoredMeasurementKind::Angle => MeasurementKind::Angle,
        StoredMeasurementKind::Dihedral => MeasurementKind::Dihedral,
    }
}

pub(super) fn stored_selection(selection: &Selection) -> StoredSelection {
    StoredSelection {
        objects: selection.objects.iter().map(ToString::to_string).collect(),
        atoms: selection.atoms.iter().map(ToString::to_string).collect(),
        bonds: selection.bonds.iter().map(ToString::to_string).collect(),
    }
}

pub(super) fn read_selection(selection: StoredSelection) -> Result<Selection, String> {
    fn distinct<T: Ord>(
        values: Vec<String>,
        parse: fn(&str) -> Result<T, String>,
    ) -> Result<BTreeSet<T>, String> {
        let mut parsed = BTreeSet::new();
        for value in values {
            if !parsed.insert(parse(&value)?) {
                return Err(format!("selection repeats identifier {value:?}"));
            }
        }
        Ok(parsed)
    }
    Ok(Selection {
        objects: distinct(selection.objects, instance_id)?,
        atoms: distinct(selection.atoms, atom_id)?,
        bonds: distinct(selection.bonds, bond_id)?,
    })
}
