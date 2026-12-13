//! Conservative persistence weights, independent of a serializer. Providers verify that
//! their stored document and draft representations fit these reservations. Variable-sized
//! histories use a byte-oriented budget because text and multi-point geometry vary in size.

use super::{Change, ChangeSet, Content, Document, FragmentDisplay};
use crate::scene::{Graphic, GraphicShape, SceneObject, Selection};
use crate::stereo_group::StereoGroup;
use std::collections::HashSet;

// Each reservation includes field/identifier overhead. Identifiers need at most 11 ASCII
// bytes, floats at most 32; ID list entries reserve 16. Control-free text reserves twice its
// UTF-8 length for quotes/backslashes, plus run metadata (including the longest script, weight and style).
// A v16 run has at most 170 compact JSON metadata bytes: 89 for text/script/
// weight/style/font (sans-serif is longest), 29 for size_pt (bounded floats need
// at most 18 characters), 18 for ,"color":"#RRGGBB", and
// 18 for ,"underline":false, and 16 for ,"outline":false.
// v17 adds 15 bytes for ,"shadow":false. The 192-byte encoding reservation covers all run metadata and every finite 4–72 pt override.
// The caption-level 256-byte overhead also covers the bounded v11 alignment enum.
const ATOM: usize = 512;
const BOND: usize = 256;
const POSITION: usize = 192;
const REFERENCE: usize = 128;
const STEREO: usize = 256;
// v22 adds another required settings boolean. Keep the v16–21 admission budget
// unchanged; reserve extra physical bytes for current and both history sides.
const SETTINGS_ADMISSION: usize = 256;
const SETTINGS: usize = 320;
// v32 page setup: at most 402 compact JSON bytes per present side (eight finite floats at
// 32 bytes each, plus keys). A "page_setup":null key fits the existing 4096-byte document and
// 256-byte history envelopes, like v23's empty display_labels key.
const PAGE_SETUP: usize = 512;
// Three IDs in content; the history form also carries both optional terminal IDs.
const ABBREVIATION: usize = 192;
// v33: one non-null arrow reserves 96 bytes; see the bound notes above history_weight.
const ARROW: usize = 96;
// v34: one non-null graphic style reserves 64 bytes. Its longest JSON,
// `,"style":{"color":"#RRGGBB","dash":"dashed","fill":"#RRGGBB"}`, is 61 bytes ("dotted" is
// as long); 64 is the next multiple of 32. See the bound notes above history_weight.
const STYLE: usize = 64;
// v34: the 13-byte `,"style":null` key that every graphic state now carries, reserved in the
// physical weight of a two-point graphic only, so admission weights stay unchanged.
const STYLE_KEY: usize = 32;
// v35: one symbol state reserves 224 bytes. Its longest JSON,
// `{"id":"s1000000000","state":{"kind":"symbol","symbol":"circled_minus","position":{"x":X,"y":Y},"angle_deg":A,"color":"#RRGGBB"}}`
// with three 24-byte f64 lexemes, is 197 bytes; 224 is the next multiple of 32. A symbol is
// fixed-size, so it is not a variable-size object.
const SYMBOL: usize = 224;
// v36: one orbital state reserves 256 bytes. Its longest JSON,
// `{"id":"s1000000000","state":{"kind":"orbital","orbital":"hybrid_minus","position":{"x":X,"y":Y},"size":S,"angle_deg":A,"fill":"filled","color":"#RRGGBB"}}`
// with 24-byte x and y lexemes, an 18-byte size (4–200, no exponent) and a 23-byte angle, is 239
// bytes (shaded is as long as filled and not allowed on hybrids); 256 is the next multiple of 32.
// An orbital is fixed-size.
const ORBITAL: usize = 256;
// v37: one non-null image crop reserves 64 bytes. Its longest JSON,
// `,"crop":{"x":1024,"y":1024,"width":1024,"height":1024}`, is 54 bytes (a PNG edge is at most
// 2048 px, so each value has at most four digits); 64 is the next multiple of 32. The 12-byte
// `,"crop":null` of an uncropped image fits the image's 512-byte reservation, so the weights of
// uncropped images stay unchanged.
const IMAGE_CROP: usize = 64;
// v38: one stored 3D atom coordinate reserves 160 bytes. Its longest current JSON,
// `,"xyz":{"x":X,"y":Y,"z":Z}` with three 32-byte float lexemes, is 119 bytes. A history change
// `{"instance":"s4294967295","atom":"a4294967295","before":{..},"after":{..}}` is at most 291
// bytes (<= 64 + 2 x 160), a one-sided one 183 bytes, and the 20-byte `,"coordinates_3d":[]` list
// key of a history entry fits the remaining slack. Positions without one write no key, so earlier
// weights are unchanged.
const COORDINATE_3D: usize = 160;
// v39: a geometry object reserves GEOMETRY plus GEOMETRY_BASIS per basis entry. Its longest JSON
// without basis entries,
// `{"id":"s1000000000","state":{"kind":"geometry","geometry":"point_at_distance","basis":[],"value":V,"color":"#RRGGBB"}}`
// with a 24-byte value lexeme, is 141 bytes; the longest entry,
// `{"instance":"s4294967295","atom":"a4294967295"}` plus its comma, is 48 bytes. Its size varies
// with up to 64 entries, like a polygon's vertices, so every geometry object is variable-size and
// activates the shared byte budgets.
const GEOMETRY: usize = 256;
const GEOMETRY_BASIS: usize = 64;
// v40: one measurement state reserves 384 bytes. Its longest JSON,
// `{"id":"s1000000000","state":{"kind":"measurement","measurement":"dihedral","basis":[E,E,E,E],"label_offset":{"dx":X,"dy":Y},"color":"#RRGGBB"}}`
// with four 47-byte entries `{"instance":"s4294967295","atom":"a4294967295"}` and two 24-byte f64
// lexemes, is 373 bytes; 384 is the next multiple of 32. A measurement has at most four basis
// entries, so it is fixed-size and not a variable-size object.
const MEASUREMENT: usize = 384;

fn text_weight(text: &str) -> usize {
    128_usize.saturating_add(text.len().saturating_mul(2))
}

fn fragment_display_weight(display: &FragmentDisplay) -> usize {
    // One baseline run fits v24's fixed reservation. Extra runs reserve their full
    // text/script JSON metadata while preserving every legacy admission weight.
    let bytes: usize = display.runs.iter().map(|run| run.text.len()).sum();
    128 + ids_weight(display.members.len())
        + 128
        + bytes * 2
        + display.runs.len().saturating_sub(1) * 64
}

fn ids_weight(count: usize) -> usize {
    32_usize.saturating_add(count.saturating_mul(16))
}

fn arrow_weight(graphic: &Graphic) -> usize {
    if graphic.arrow.is_some() { ARROW } else { 0 }
}

fn style_weight(graphic: &Graphic) -> usize {
    if graphic.style.is_some() { STYLE } else { 0 }
}

fn object_weight(object: &SceneObject) -> usize {
    object_weight_with(object, false)
}

fn admission_object_weight(object: &SceneObject) -> usize {
    object_weight_with(object, true)
}

fn object_weight_with(object: &SceneObject, admission: bool) -> usize {
    match object {
        SceneObject::Instance => 128,
        SceneObject::Image(image) => {
            512 + image.asset.data_base64().len() * 2
                + if image.crop.is_some() { IMAGE_CROP } else { 0 }
        }
        // Each polygon or cubic defining point reserves two finite coordinate lexemes and JSON field overhead.
        SceneObject::Graphic(graphic)
            if matches!(graphic.shape, GraphicShape::Polygon | GraphicShape::Spline) =>
        {
            256 + 96 * graphic.points.len() + arrow_weight(graphic) + style_weight(graphic)
        }
        // Native v26's width field still fits this reservation: at most 244 JSON
        // bytes for id/state, the longest two-point shape and five <=25-byte f64 lexemes.
        // Keeping it unchanged preserves every old current/history admission limit.
        SceneObject::Graphic(graphic) => {
            256 + arrow_weight(graphic)
                + style_weight(graphic)
                + if admission { 0 } else { STYLE_KEY }
        }
        SceneObject::Group { children } => 128 + ids_weight(children.len()),
        SceneObject::Symbol(_) => SYMBOL,
        SceneObject::Orbital(_) => ORBITAL,
        SceneObject::Geometry(geometry) => GEOMETRY + GEOMETRY_BASIS * geometry.basis.len(),
        SceneObject::Measurement(_) => MEASUREMENT,
        SceneObject::Caption(caption) => caption.runs.iter().fold(256_usize, |total, run| {
            total
                .saturating_add(if admission {
                    if run.shadow {
                        224
                    } else if run.outline {
                        192
                    } else {
                        160
                    }
                } else {
                    192
                })
                .saturating_add(run.text.len().saturating_mul(2))
        }),
    }
}

fn group_weight(group: &StereoGroup) -> usize {
    128 + ids_weight(group.members().len())
}

fn selection_weight(selection: &Selection) -> usize {
    128 + ids_weight(selection.objects.len() + selection.atoms.len() + selection.bonds.len())
}

fn changed_weight<K, T>(changes: &[(K, Change<Option<T>>)], weight: impl Fn(&T) -> usize) -> usize {
    changes.iter().fold(0_usize, |total, (_, change)| {
        total
            .saturating_add(64)
            .saturating_add(change.before.as_ref().map_or(0, &weight))
            .saturating_add(change.after.as_ref().map_or(0, &weight))
    })
}

// Preserve v15/v16 admission weights when shadow=false, including existing histories.
// v17 run metadata is at most 185 bytes (v16's 170 plus ,"shadow":false).
// Reserve 192 bytes physically. History encoding <=192/160=6/5 of admission.
// Current content has <=1,000 objects and <=32 runs each, so the extra physical
// reservation over admission is <=32*32,000 =1,024,000 bytes (regardless of text).
// Whole-file bound: 48 MiB +1,024,000 +8 MiB*6/5 =61,421,977.6 bytes <64 MiB,
// v22 settings add <=64*(1+2*100)=12,864 physical bytes, for <=61,434,842.
// v23 display-label strings reserve 192 + 2*UTF8 bytes each in content and
// 64 + both optional sides in history, at least their complete JSON representation.
// They activate the same byte budgets without changing any old caption weight.
// The extra empty display_labels list key fits each existing 256-byte history
// envelope and 4096-byte document/draft envelope, so the physical bound is unchanged.
// v24 fragment displays reserve 128 bytes plus the full member-ID list and escaped text.
// Both history sides use the same reservation, and any current/history fragment display
// activates the existing byte budgets. Empty field keys fit the existing envelopes, so
// old documents retain their admission weights and the physical 64 MiB bound is unchanged.
// v25's first text/script run fits that existing fixed fragment reservation; each
// additional nonempty run reserves 64 metadata bytes beyond its escaped UTF-8 text.
// Admission and physical weights use the same run reservation, so the bound remains.
// v29 cubic splines reserve 640 bytes (256 + 96 * 4) and activate these same budgets.
// v28 polygons reserve 256 + 96 bytes per vertex for admission and physical encoding.
// Current or history-only polygons activate these budgets; original two-point graphics
// retain their exact 256-byte weight. Polygon reservations do not increase the bound.
// This leaves >5 MiB reserve; the 4 KiB envelope already covers document/draft metadata.
// v32 page setups add <=512*(1+2*100)=102,912 physical bytes, for <=61,537,754.
// v33 adds a nullable `arrow` key to every graphic state. A non-null arrow reserves 96 more
// bytes for admission and physical encoding. Its longest JSON,
// `,"arrow":{"start":"half_right","end":"half_right","variant":"single"}`, is 69 bytes.
// The 13-byte `,"arrow":null` of an arrowless graphic is not reserved, so old documents keep
// their admission weights. Its worst case still fits the 256-byte two-point reservation: the
// 244-byte bound in `object_weight_with` assumes 25-byte f64 lexemes, but serde_json writes at
// most 24, so an arrowless graphic is at most 239 + 13 = 252 bytes.
// v34 adds a nullable `style` key to every graphic state. A non-null style reserves 64 more
// bytes for admission and physical encoding (longest JSON 61 bytes). The 13-byte `,"style":null`
// takes an arrowless, styleless two-point graphic to at most 239 + 13 + 13 = 265 bytes, so its
// physical weight reserves STYLE_KEY = 32 more (288); admission weights are unchanged. That is
// at most 32 extra physical bytes per current object, inside the existing <=1,024 per object
// (1,000 x 1,024 = 1,024,000) current reserve, and 288/256 < 6/5 for history, so the
// 61,537,754-byte whole-file bound is unchanged.
// v35 adds symbol objects at a fixed SYMBOL reservation; earlier weights are unchanged.
// Symbols have equal admission and physical weights, so they add no reserve over admission.
// v36 adds orbital objects at a fixed ORBITAL reservation; orbitals have equal admission and
// physical weights, so they add no reserve over admission.
// v37 adds a nullable `crop` key to every image state. A non-null crop reserves IMAGE_CROP more
// bytes for admission and physical encoding. Images have equal admission and physical weights,
// so they add no reserve over admission.
// v38 adds stored 3D coordinates at COORDINATE_3D; their admission and physical weights are
// equal, so they add no reserve over admission and the 61,537,754-byte bound is unchanged.
// v39 adds geometry objects at GEOMETRY + GEOMETRY_BASIS per entry; admission and physical weights
// are equal, so they add no reserve over admission and the 61,537,754-byte bound is unchanged.
// v40 adds measurement objects at a fixed MEASUREMENT reservation; admission and physical weights
// are equal, so they add no reserve over admission and the 61,537,754-byte bound is unchanged.
pub(super) fn history_weight<'a>(sets: impl IntoIterator<Item = &'a ChangeSet>) -> usize {
    sets.into_iter().fold(0_usize, |total, set| {
        total.saturating_add(set.history_admission_weight())
    })
}

fn variable_size_object(object: &SceneObject) -> bool {
    matches!(
        object,
        SceneObject::Caption(_) | SceneObject::Image(_) | SceneObject::Geometry(_)
    ) || matches!(object, SceneObject::Graphic(graphic) if matches!(graphic.shape, GraphicShape::Polygon | GraphicShape::Spline))
}

pub(super) fn history_image_pixels<'a>(sets: impl IntoIterator<Item = &'a ChangeSet>) -> u64 {
    let mut seen = HashSet::new();
    let mut pixels = 0;
    for set in sets {
        for (_, change) in &set.objects {
            for object in [&change.before, &change.after].into_iter().flatten() {
                if let SceneObject::Image(image) = object
                    && seen.insert(image.asset.data_base64())
                {
                    pixels += image.asset.pixels();
                }
            }
        }
    }
    pixels
}
impl Content {
    pub(super) fn current_image_pixels(&self) -> u64 {
        self.scene
            .objects
            .values()
            .filter_map(|object| {
                if let SceneObject::Image(image) = object {
                    Some(image.asset.pixels())
                } else {
                    None
                }
            })
            .sum()
    }

    pub(super) fn has_variable_size(&self) -> bool {
        !self.fragment_displays.is_empty()
            || !self.display_labels.is_empty()
            || self.scene.objects.values().any(variable_size_object)
    }

    pub(super) fn persistence_weight(&self, selection: &Selection) -> usize {
        self.weight(selection, object_weight, SETTINGS)
    }

    pub(super) fn caption_admission_weight(&self, selection: &Selection) -> usize {
        self.weight(selection, admission_object_weight, SETTINGS_ADMISSION)
    }

    fn weight(
        &self,
        selection: &Selection,
        object_weight: fn(&SceneObject) -> usize,
        settings_weight: usize,
    ) -> usize {
        // Format/draft envelopes, counters, document metadata and all fixed list keys.
        4096 + text_weight(&self.title)
            + settings_weight
            + self.page_setup.map_or(0, |_| PAGE_SETUP)
            + self.atoms.len() * ATOM
            + self.bonds.len() * BOND
            + self.positions.len() * POSITION
            + self.coordinates_3d.len() * COORDINATE_3D
            + self.references.len() * REFERENCE
            + self.stereo.len() * STEREO
            + self
                .fragment_displays
                .values()
                .map(fragment_display_weight)
                .sum::<usize>()
            + self.abbreviations.len() * ABBREVIATION
            + self
                .display_labels
                .values()
                .map(|text| text_weight(text) + 64)
                .sum::<usize>()
            + ids_weight(self.scene.roots.len())
            + self
                .scene
                .objects
                .values()
                .map(object_weight)
                .sum::<usize>()
            + self
                .stereo_groups
                .iter()
                .map(|(_, group)| group_weight(group))
                .sum::<usize>()
            + selection_weight(selection)
    }
}

impl ChangeSet {
    pub(super) fn has_images(&self) -> bool {
        self.objects.iter().any(|(_, change)| {
            [&change.before, &change.after]
                .into_iter()
                .flatten()
                .any(|object| matches!(object, SceneObject::Image(_)))
        })
    }

    pub(super) fn has_graphic_shape(&self, shape: GraphicShape) -> bool {
        self.objects.iter().any(|(_, change)| {
            [&change.before, &change.after].into_iter().flatten().any(
                |object| matches!(object, SceneObject::Graphic(graphic) if graphic.shape == shape),
            )
        })
    }

    pub(super) fn has_variable_size(&self) -> bool {
        !self.fragment_displays.is_empty()
            || !self.display_labels.is_empty()
            || self.objects.iter().any(|(_, change)| {
                [&change.before, &change.after]
                    .into_iter()
                    .flatten()
                    .any(variable_size_object)
            })
    }

    pub(super) fn persistence_weight(&self) -> usize {
        self.weight(object_weight, SETTINGS)
    }

    pub(super) fn history_admission_weight(&self) -> usize {
        self.weight(admission_object_weight, SETTINGS_ADMISSION)
    }

    fn weight(&self, object_weight: fn(&SceneObject) -> usize, settings_weight: usize) -> usize {
        let mut total = 256
            + selection_weight(&self.selection.before)
            + selection_weight(&self.selection.after);
        if let Some(title) = &self.title {
            total += text_weight(&title.before) + text_weight(&title.after);
        }
        if self.settings.is_some() {
            total += 2 * settings_weight;
        }
        if let Some(change) = &self.page_setup {
            total +=
                change.before.map_or(0, |_| PAGE_SETUP) + change.after.map_or(0, |_| PAGE_SETUP);
        }
        if let Some(roots) = &self.roots {
            total += ids_weight(roots.before.len()) + ids_weight(roots.after.len());
        }
        total
            .saturating_add(changed_weight(
                &self.fragment_displays,
                fragment_display_weight,
            ))
            .saturating_add(changed_weight(&self.atoms, |_| ATOM))
            .saturating_add(changed_weight(&self.bonds, |_| BOND))
            .saturating_add(changed_weight(&self.positions, |_| POSITION))
            .saturating_add(changed_weight(&self.coordinates_3d, |_| COORDINATE_3D))
            .saturating_add(changed_weight(&self.stereo, |_| STEREO))
            .saturating_add(changed_weight(&self.stereo_groups, group_weight))
            .saturating_add(changed_weight(&self.objects, object_weight))
            .saturating_add(self.references.len().saturating_mul(REFERENCE))
            .saturating_add(self.abbreviations.len().saturating_mul(ABBREVIATION))
            .saturating_add(changed_weight(&self.display_labels, |text| {
                text_weight(text) + 64
            }))
    }
}

impl Document {
    /// Conservative persistence reservation for current content and both history stacks.
    /// This is neither memory usage nor an exact serialized size; providers must verify
    /// that their encoding fits it. States with variable-sized text, polygons or splines reserve at most
    /// 61,537,754 bytes (48 MiB + 1,024,000 + 8 MiB × 6/5 + 12,864 + 102,912), below the 64 MiB
    /// native limit, including fixed file/draft envelopes.
    #[must_use]
    pub fn persistence_weight(&self) -> usize {
        self.content
            .persistence_weight(&self.selection)
            .saturating_add(
                self.undo
                    .iter()
                    .chain(&self.redo)
                    .fold(0_usize, |total, set| {
                        total.saturating_add(set.persistence_weight())
                    }),
            )
    }
}
