//! The raster losses of a PNG or PDF export (P39 S1, P40 S4a), computed before the export draws
//! the picture, from the drawn text (`svg::drawn_text`) and the bundled faces of the rasterizer or
//! the PDF writer. Feature order:
//! `raster_font_substituted`, then `raster_glyph_missing`; one loss per feature.

use std::collections::{BTreeMap, BTreeSet};

use super::{Loss, LossConsent, LossDisposition, SemanticImpact};
use crate::raster::{BundledFace, BundledFonts, FaceRequest};
use crate::svg::{DrawnText, TextOwner, id_list};

/// The raster losses of drawing the `texts` (`svg::drawn_text`) with `rasterizer`:
/// `raster_font_substituted` first, then `raster_glyph_missing`, each only when it applies.
#[must_use]
pub(super) fn raster_losses<F: BundledFonts + ?Sized>(
    texts: &[DrawnText],
    rasterizer: &F,
) -> Vec<Loss> {
    substitutions(texts, rasterizer)
        .into_iter()
        .chain(missing_glyphs(texts, rasterizer))
        .collect()
}

/// The loss of text that is drawn with a face other than the requested one. A requested face that
/// the bundle lacks is drawn with the face the rasterizer resolves it to, and a character that the
/// requested face lacks is drawn with another bundled face. `None` when neither happens.
fn substitutions<F: BundledFonts + ?Sized>(texts: &[DrawnText], rasterizer: &F) -> Option<Loss> {
    // The rasterizer is asked once per request and once per (request, character) pair.
    let mut faces: BTreeMap<FaceRequest, Option<BundledFace>> = BTreeMap::new();
    let mut fallbacks: BTreeMap<(FaceRequest, char), Option<BundledFace>> = BTreeMap::new();
    // The characters that each request draws with each fallback face, in report order.
    let mut characters: BTreeMap<(FaceRequest, &'static str), BTreeSet<char>> = BTreeMap::new();
    let mut label_substituted = false;
    let mut caption_ids: BTreeSet<String> = BTreeSet::new();
    for text in texts {
        // An empty run draws no glyph, so it cannot be drawn with a substitute.
        if text.text.is_empty() {
            continue;
        }
        let request = FaceRequest {
            family: text.family,
            weight: text.weight,
            italic: text.italic,
        };
        let face = *faces
            .entry(request)
            .or_insert_with(|| rasterizer.face_for(request));
        let mut substituted = !is_exact(request, face);
        for character in text.text.chars() {
            let fallback = *fallbacks
                .entry((request, character))
                .or_insert_with(|| rasterizer.fallback_for(request, character));
            if let Some(fallback) = fallback {
                characters
                    .entry((request, fallback.name))
                    .or_default()
                    .insert(character);
                substituted = true;
            }
        }
        if substituted {
            match &text.owner {
                // A label's or a measurement label's font is a document setting, so the report
                // names the settings.
                TextOwner::Atom(_) | TextOwner::Measurement(_) => label_substituted = true,
                TextOwner::Caption(id) => {
                    caption_ids.insert(id.clone());
                }
            }
        }
    }
    let face_entries: Vec<String> = faces
        .iter()
        .filter(|&(request, face)| !is_exact(*request, *face))
        .map(|(request, face)| {
            let bundled = face.map_or("no bundled face", |bundled| bundled.name);
            format!("{} -> {bundled}", describe(*request))
        })
        .collect();
    let character_entries: Vec<String> = characters
        .iter()
        .map(|((request, name), set)| {
            format!(
                "{} characters {} -> {name}",
                describe(*request),
                code_point_list(set)
            )
        })
        .collect();
    if face_entries.is_empty() && character_entries.is_empty() {
        return None;
    }
    let mut sentences = Vec::new();
    if !face_entries.is_empty() {
        sentences.push(format!(
            "These requested faces are not bundled and are drawn with another face: {}.",
            face_entries.join("; ")
        ));
    }
    if !character_entries.is_empty() {
        sentences.push(format!(
            "These characters are missing from their requested face and are drawn with another \
             bundled face: {}.",
            character_entries.join("; ")
        ));
    }
    Some(Loss {
        feature: "raster_font_substituted".into(),
        source_path: source_path(label_substituted, &BTreeSet::new(), &caption_ids),
        disposition: LossDisposition::Normalized,
        reason: format!(
            "The picture draws text with the bundled fonts only. {}",
            sentences.join(" ")
        ),
        semantic_impact: SemanticImpact::Rendering,
        consent: LossConsent::NotRequired,
    })
}

/// The loss of characters that no bundled face has a glyph for, so the picture does not draw them
/// as written. It names the atoms, captions and measurements whose text holds them. `None` when
/// every drawn character is covered.
fn missing_glyphs<F: BundledFonts + ?Sized>(texts: &[DrawnText], rasterizer: &F) -> Option<Loss> {
    // The rasterizer is asked once per character.
    let mut covered: BTreeMap<char, bool> = BTreeMap::new();
    let mut characters: BTreeSet<char> = BTreeSet::new();
    let mut atom_ids: BTreeSet<String> = BTreeSet::new();
    let mut caption_ids: BTreeSet<String> = BTreeSet::new();
    for text in texts {
        for character in text.text.chars() {
            let is_covered = *covered
                .entry(character)
                .or_insert_with(|| rasterizer.covers(character));
            if is_covered {
                continue;
            }
            characters.insert(character);
            match &text.owner {
                TextOwner::Atom(id) => {
                    atom_ids.insert(id.clone());
                }
                // A measurement is a scene object, named under document.scene.objects as a
                // caption is.
                TextOwner::Caption(id) | TextOwner::Measurement(id) => {
                    caption_ids.insert(id.clone());
                }
            }
        }
    }
    if characters.is_empty() {
        return None;
    }
    Some(Loss {
        feature: "raster_glyph_missing".into(),
        source_path: source_path(false, &atom_ids, &caption_ids),
        disposition: LossDisposition::Dropped,
        reason: format!(
            "No bundled font has a glyph for {}; the picture does not show these characters as \
             written.",
            code_point_list(&characters)
        ),
        semantic_impact: SemanticImpact::Rendering,
        consent: LossConsent::Required,
    })
}

/// Whether the picture draws `request` with `face` as requested, at its weight and style. The
/// family is not compared: a `BundledFace` names none, and the bundle has a face for every generic
/// family, so the rasterizer does not resolve a request to another family.
fn is_exact(request: FaceRequest, face: Option<BundledFace>) -> bool {
    face.is_some_and(|face| face.weight == request.weight && face.italic == request.italic)
}

/// The requested face as the report names it, such as `serif 500` or `sans-serif 400 italic`.
fn describe(request: FaceRequest) -> String {
    let style = if request.italic { " italic" } else { "" };
    format!("{} {}{style}", request.family.css_name(), request.weight)
}

/// The characters as `U+XXXX (c)`, in code point order.
fn code_point_list(characters: &BTreeSet<char>) -> String {
    let shown: Vec<String> = characters
        .iter()
        .map(|&character| format!("U+{:04X} ({character})", u32::from(character)))
        .collect();
    shown.join(", ")
}

/// The source path of a loss, joined with ` / `: `document.settings` when `settings` holds, then the
/// atoms and then the captions and measurements by their IDs. An empty set of IDs names nothing.
fn source_path(
    settings: bool,
    atom_ids: &BTreeSet<String>,
    caption_ids: &BTreeSet<String>,
) -> String {
    let mut parts = Vec::new();
    if settings {
        parts.push("document.settings".to_owned());
    }
    if let Some(list) = id_list(atom_ids.iter().map(String::as_str).collect()) {
        parts.push(format!("document.atoms{list}"));
    }
    if let Some(list) = id_list(caption_ids.iter().map(String::as_str).collect()) {
        parts.push(format!("document.scene.objects{list}"));
    }
    parts.join(" / ")
}
