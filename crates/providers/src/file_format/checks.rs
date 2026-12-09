//! Version-gated checks on the raw JSON for the fields whose shared-shape defaults exist only for
//! migration.

use chemifree_domain::document::DocumentParts;
use chemifree_domain::scene::SceneObject;

use super::{FORMAT_VERSION, Version, earlier, parse};

/// The shared scene DTO default is migration-only, including every history side.
pub(super) fn check_graphic_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    fn visit(
        value: &serde_json::Value,
        width_field: bool,
        ellipse: bool,
        polygon: bool,
        spline: bool,
        images: bool,
        orientation: bool,
    ) -> Result<(), String> {
        match value {
            serde_json::Value::Object(object) => {
                if !images
                    && object.get("kind").and_then(serde_json::Value::as_str) == Some("image")
                {
                    return Err("Embedded images require native v30 and are forbidden in v1–29, including history.".into());
                }
                if object.get("kind").and_then(serde_json::Value::as_str) == Some("image")
                    && (object.contains_key("orientation") != orientation
                        || (orientation && !object["orientation"].is_object()))
                {
                    return Err("Image orientation is required as an object in v31–33 and forbidden in v1–30, including history.".into());
                }
                if !spline
                    && object.get("kind").and_then(serde_json::Value::as_str) == Some("graphic")
                    && object.get("shape").and_then(serde_json::Value::as_str) == Some("spline")
                {
                    return Err("Spline graphics require native v29 and are forbidden in v1–28, including history.".into());
                }
                if !polygon
                    && object.get("kind").and_then(serde_json::Value::as_str) == Some("graphic")
                    && object.get("shape").and_then(serde_json::Value::as_str) == Some("polygon")
                {
                    return Err("Polygon graphics require native v28 and are forbidden in v1–27, including history.".into());
                }
                if object.get("kind").and_then(serde_json::Value::as_str) == Some("graphic") {
                    if object.contains_key("line_width_pt") != width_field {
                        return Err("Graphic line_width_pt is required in v26+ and forbidden in v1–25, including history.".into());
                    }
                    if !ellipse
                        && object.get("shape").and_then(serde_json::Value::as_str)
                            == Some("ellipse")
                    {
                        return Err("Ellipse graphics require native v27 and are forbidden in v1–26, including history.".into());
                    }
                }
                for child in object.values() {
                    visit(
                        child,
                        width_field,
                        ellipse,
                        polygon,
                        spline,
                        images,
                        orientation,
                    )?;
                }
            }
            serde_json::Value::Array(values) => {
                for child in values {
                    visit(
                        child,
                        width_field,
                        ellipse,
                        polygon,
                        spline,
                        images,
                        orientation,
                    )?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    visit(
        &parse(bytes, "document or draft")?,
        matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
                | Version::TwentyEight
                | Version::TwentySeven
                | Version::TwentySix
        ),
        matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
                | Version::TwentyEight
                | Version::TwentySeven
        ),
        matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
                | Version::TwentyEight
        ),
        matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
        ),
        matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
        ),
        matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
        ),
    )
}

/// The shared DTO defaults only support migration. v9 requires the fields on every
/// current/history state; earlier headers cannot smuggle even empty v9 fields.
pub(super) fn check_abbreviation_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    let raw: serde_json::Value = parse(bytes, "document or draft")?;
    let current = matches!(
        format,
        Version::Current
            | Version::ThirtyFive
            | Version::ThirtySix
            | Version::ThirtyFour
            | Version::ThirtyThree
            | Version::ThirtyTwo
            | Version::ThirtyOne
            | Version::Thirty
            | Version::TwentyNine
            | Version::TwentyEight
            | Version::TwentySeven
            | Version::TwentySix
            | Version::TwentyFive
            | Version::TwentyFour
            | Version::TwentyThree
            | Version::TwentyTwo
            | Version::TwentyOne
            | Version::Twenty
            | Version::Nineteen
            | Version::Eighteen
            | Version::Seventeen
            | Version::Sixteen
            | Version::Fifteen
            | Version::Fourteen
            | Version::Thirteen
            | Version::Twelve
            | Version::Eleven
            | Version::Ten
            | Version::Nine
    );
    let document = raw.get("document").ok_or("missing document")?;
    let history = raw.get("history").ok_or("missing history")?;
    let mut states = vec![document];
    for stack in ["undo", "redo"] {
        let entries = history
            .get(stack)
            .and_then(serde_json::Value::as_array)
            .ok_or("missing history stack")?;
        states.extend(entries);
    }
    if states.iter().any(|state| {
        state.get("fragment_displays").is_some()
            != matches!(
                format,
                Version::Current
                    | Version::ThirtyFive
                    | Version::ThirtySix
                    | Version::ThirtyFour
                    | Version::ThirtyThree
                    | Version::ThirtyTwo
                    | Version::ThirtyOne
                    | Version::Thirty
                    | Version::TwentyNine
                    | Version::TwentyEight
                    | Version::TwentySeven
                    | Version::TwentySix
                    | Version::TwentyFive
                    | Version::TwentyFour
            )
    }) {
        return Err(
            "fragment_displays are required in v24+ and forbidden in v1–23, including history."
                .into(),
        );
    }
    let check_display = |display: &serde_json::Value| -> Result<(), String> {
        if display.is_null() {
            return Ok(());
        }
        let rich = matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
                | Version::TwentyEight
                | Version::TwentySeven
                | Version::TwentySix
                | Version::TwentyFive
        );
        if display.get("runs").is_some() != rich
            || display.get("text").is_some() == rich
            || (rich && !display["runs"].is_array())
            || (!rich && !display["text"].is_string())
        {
            return Err("Fragment display requires runs without text in v25; v24 requires text without runs, including history.".into());
        }
        Ok(())
    };
    for (index, state) in states.iter().enumerate() {
        if let Some(displays) = state
            .get("fragment_displays")
            .and_then(serde_json::Value::as_array)
        {
            for display in displays {
                if index == 0 {
                    check_display(display)?;
                } else {
                    if let Some(before) = display.get("before") {
                        check_display(before)?;
                    }
                    if let Some(after) = display.get("after") {
                        check_display(after)?;
                    }
                }
            }
        }
    }
    if states.iter().any(|state| {
        state.get("display_labels").is_some()
            != matches!(
                format,
                Version::Current
                    | Version::ThirtyFive
                    | Version::ThirtySix
                    | Version::ThirtyFour
                    | Version::ThirtyThree
                    | Version::ThirtyTwo
                    | Version::ThirtyOne
                    | Version::Thirty
                    | Version::TwentyNine
                    | Version::TwentyEight
                    | Version::TwentySeven
                    | Version::TwentySix
                    | Version::TwentyFive
                    | Version::TwentyFour
                    | Version::TwentyThree
            )
    }) {
        return Err(
            "display_labels are required in v23+ and forbidden in v1–22, including history.".into(),
        );
    }
    if states
        .iter()
        .any(|state| state.get("abbreviations").is_some() != current)
    {
        return Err(
            "Abbreviation fields are required in v9 and forbidden in v1–8, including history."
                .into(),
        );
    }
    Ok(())
}

/// Defaults are migration-only: v22 requires shadow, v21+ outline, v20+ underline,
/// v19+ style and v18+ weight
/// in every stored settings state.
pub(super) fn check_settings_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    let raw: serde_json::Value = parse(bytes, "document or draft")?;
    let current = matches!(
        format,
        Version::Current
            | Version::ThirtyFive
            | Version::ThirtySix
            | Version::ThirtyFour
            | Version::ThirtyThree
            | Version::ThirtyTwo
            | Version::ThirtyOne
            | Version::Thirty
            | Version::TwentyNine
            | Version::TwentyEight
            | Version::TwentySeven
            | Version::TwentySix
            | Version::TwentyFive
            | Version::TwentyFour
            | Version::TwentyThree
            | Version::TwentyTwo
            | Version::TwentyOne
            | Version::Twenty
            | Version::Nineteen
            | Version::Eighteen
    );
    let check = |settings: &serde_json::Value| -> Result<(), String> {
        if settings.get("label_weight").is_some() != current
            || (current && !matches!(settings["label_weight"].as_str(), Some("normal" | "bold")))
        {
            return Err("label_weight is required as normal or bold in v18–33 and forbidden in v1–17, including history.".into());
        }
        let styled = matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
                | Version::TwentyEight
                | Version::TwentySeven
                | Version::TwentySix
                | Version::TwentyFive
                | Version::TwentyFour
                | Version::TwentyThree
                | Version::TwentyTwo
                | Version::TwentyOne
                | Version::Twenty
                | Version::Nineteen
        );
        if settings.get("label_style").is_some() != styled
            || (styled && !matches!(settings["label_style"].as_str(), Some("normal" | "italic")))
        {
            return Err("label_style is required as normal or italic in v19–33 and forbidden in v1–18, including history.".into());
        }
        let underlined = matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
                | Version::TwentyEight
                | Version::TwentySeven
                | Version::TwentySix
                | Version::TwentyFive
                | Version::TwentyFour
                | Version::TwentyThree
                | Version::TwentyTwo
                | Version::TwentyOne
                | Version::Twenty
        );
        if settings.get("label_underline").is_some() != underlined
            || (underlined && !settings["label_underline"].is_boolean())
        {
            return Err("label_underline is required as a boolean in v20–33 and forbidden in v1–19, including history.".into());
        }
        let outlined = matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
                | Version::TwentyEight
                | Version::TwentySeven
                | Version::TwentySix
                | Version::TwentyFive
                | Version::TwentyFour
                | Version::TwentyThree
                | Version::TwentyTwo
                | Version::TwentyOne
        );
        if settings.get("label_outline").is_some() != outlined
            || (outlined && !settings["label_outline"].is_boolean())
        {
            return Err("label_outline is required as a boolean in v21–33 and forbidden in v1–20, including history.".into());
        }
        let shadowed = matches!(
            format,
            Version::Current
                | Version::ThirtyFive
                | Version::ThirtySix
                | Version::ThirtyFour
                | Version::ThirtyThree
                | Version::ThirtyTwo
                | Version::ThirtyOne
                | Version::Thirty
                | Version::TwentyNine
                | Version::TwentyEight
                | Version::TwentySeven
                | Version::TwentySix
                | Version::TwentyFive
                | Version::TwentyFour
                | Version::TwentyThree
                | Version::TwentyTwo
        );
        if settings.get("label_shadow").is_some() != shadowed
            || (shadowed && !settings["label_shadow"].is_boolean())
        {
            return Err("label_shadow is required as a boolean in v22–33 and forbidden in v1–21, including history.".into());
        }
        Ok(())
    };
    if let Some(settings) = raw["document"].get("settings") {
        check(settings)?;
    }
    for stack in ["undo", "redo"] {
        if let Some(entries) = raw["history"][stack].as_array() {
            for entry in entries {
                if let Some(settings) = entry.get("settings").filter(|value| !value.is_null()) {
                    check(&settings["before"])?;
                    check(&settings["after"])?;
                }
            }
        }
    }
    Ok(())
}

/// v32–33 require `page_setup` (`null` or an object) in the document and in every undo and redo
/// entry; v1–31 forbid the key there. The shared shape's default serves migration only.
pub(super) fn check_page_setup_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    let raw: serde_json::Value = parse(bytes, "document or draft")?;
    let current = matches!(
        format,
        Version::Current
            | Version::ThirtyFive
            | Version::ThirtySix
            | Version::ThirtyFour
            | Version::ThirtyThree
            | Version::ThirtyTwo
    );
    let check = |holder: &serde_json::Value| -> Result<(), String> {
        match holder.get("page_setup") {
            Some(value) if current && (value.is_null() || value.is_object()) => Ok(()),
            None if !current => Ok(()),
            _ => Err("page_setup is required as null or an object in v32–33 and forbidden in v1–31, including history.".into()),
        }
    };
    check(&raw["document"])?;
    for stack in ["undo", "redo"] {
        if let Some(entries) = raw["history"][stack].as_array() {
            for entry in entries {
                check(entry)?;
            }
        }
    }
    Ok(())
}

/// v33–37 require a nullable `arrow` on every graphic state, current and history; v1–32
/// forbid the key, even as null and even in a history-only state.
pub(super) fn check_arrow_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    check_graphic_key(
        bytes,
        "arrow",
        matches!(
            format,
            Version::Current
                | Version::ThirtySix
                | Version::ThirtyFive
                | Version::ThirtyFour
                | Version::ThirtyThree
        ),
        serde_json::Value::is_object,
        "Graphic arrow is required as null or an object in v33–37 and forbidden in v1–32, including history.",
    )
}

/// v34–37 require a nullable `style` on every graphic state, current and history, as null or an
/// object with the keys color, dash and fill; v1–33 forbid the key, even as null and even in a
/// history-only state.
pub(super) fn check_style_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    check_graphic_key(
        bytes,
        "style",
        matches!(
            format,
            Version::Current | Version::ThirtySix | Version::ThirtyFive | Version::ThirtyFour
        ),
        |style| {
            style.as_object().is_some_and(|fields| {
                ["color", "dash", "fill"]
                    .iter()
                    .all(|key| fields.contains_key(*key))
            })
        },
        "Graphic style is required as null or an object with color, dash and fill in v34–37 and forbidden in v1–33, including history.",
    )
}

/// Walks every graphic state, current and history: when `required`, each graphic must carry `key`
/// as null or a value `present` accepts; otherwise the key must be absent, even as null.
fn check_graphic_key(
    bytes: &[u8],
    key: &str,
    required: bool,
    present: fn(&serde_json::Value) -> bool,
    message: &str,
) -> Result<(), String> {
    check_object_kind(bytes, "graphic", &|object| {
        let valid = match object.get(key) {
            Some(field) => required && (field.is_null() || present(field)),
            None => !required,
        };
        if valid { Ok(()) } else { Err(message.into()) }
    })
}

/// Applies `check` to every object whose `kind` is `kind`, anywhere in the document or draft:
/// current state and every history entry.
fn check_object_kind<F>(bytes: &[u8], kind: &str, check: &F) -> Result<(), String>
where
    F: Fn(&serde_json::Map<String, serde_json::Value>) -> Result<(), String>,
{
    fn visit<F>(value: &serde_json::Value, kind: &str, check: &F) -> Result<(), String>
    where
        F: Fn(&serde_json::Map<String, serde_json::Value>) -> Result<(), String>,
    {
        match value {
            serde_json::Value::Object(object) => {
                if object.get("kind").and_then(serde_json::Value::as_str) == Some(kind) {
                    check(object)?;
                }
                for child in object.values() {
                    visit(child, kind, check)?;
                }
            }
            serde_json::Value::Array(values) => {
                for child in values {
                    visit(child, kind, check)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    visit(&parse(bytes, "document or draft")?, kind, check)
}

/// A scene object kind that must carry `color` in the versions that allow it.
struct ColoredKind {
    /// The `kind` tag, lowercase.
    tag: &'static str,
    /// The capitalized name in messages.
    name: &'static str,
    /// The versions that forbid the kind, as written in messages.
    forbidden: &'static str,
    /// The versions that require `color`, as written in messages.
    required: &'static str,
}

/// Every state of the kind, current and history, is forbidden unless `allowed`; when it is
/// allowed, `color` (null or a string) is required.
fn check_colored_kind(bytes: &[u8], kind: &ColoredKind, allowed: bool) -> Result<(), String> {
    check_object_kind(bytes, kind.tag, &|object| {
        if !allowed {
            return Err(format!(
                "{} objects are forbidden in {}, including history.",
                kind.name, kind.forbidden
            ));
        }
        if !object.contains_key("color") {
            return Err(format!(
                "{} color is required as null or a string in {}.",
                kind.name, kind.required
            ));
        }
        Ok(())
    })
}

/// v35–37 require `color` (null or a string) on every symbol state, current and history; v1–34
/// forbid symbol objects, even in a history-only state.
pub(super) fn check_symbol_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    const SYMBOL: ColoredKind = ColoredKind {
        tag: "symbol",
        name: "Symbol",
        forbidden: "v1–34",
        required: "v35–37",
    };
    check_colored_kind(
        bytes,
        &SYMBOL,
        matches!(
            format,
            Version::Current | Version::ThirtySix | Version::ThirtyFive
        ),
    )
}

/// v36–37 require `color` (null or a string) on every orbital state, current and history; v1–35
/// forbid orbital objects, even in a history-only state.
pub(super) fn check_orbital_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    const ORBITAL: ColoredKind = ColoredKind {
        tag: "orbital",
        name: "Orbital",
        forbidden: "v1–35",
        required: "v36–37",
    };
    check_colored_kind(
        bytes,
        &ORBITAL,
        matches!(format, Version::Current | Version::ThirtySix),
    )
}

/// v37 requires `crop` on every image state, current and history: null or an object with exactly
/// `x`, `y`, `width` and `height` (their values are checked by the stored shape and the domain).
/// v1–36 forbid the key, even as null, including history.
pub(super) fn check_image_crop_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    let required = format == Version::Current;
    check_object_kind(bytes, "image", &|object| {
        match (required, object.get("crop")) {
            (true, Some(serde_json::Value::Null)) | (false, None) => Ok(()),
            (true, Some(serde_json::Value::Object(crop))) if has_crop_keys(crop) => Ok(()),
            (true, _) => Err("Image crop is required as null or an object with exactly x, y, width and height in v37, including history.".into()),
            (false, Some(_)) => Err("Image crop is forbidden in v1–36, including history.".into()),
        }
    })
}

/// Whether `crop` has exactly the four keys of a crop rectangle.
fn has_crop_keys(crop: &serde_json::Map<String, serde_json::Value>) -> bool {
    let keys = ["x", "y", "width", "height"];
    crop.len() == keys.len() && keys.iter().all(|key| crop.contains_key(*key))
}

/// Required caption fields are versioned for every current and historical state.
pub(super) fn check_caption_fields(bytes: &[u8], format: Version) -> Result<(), String> {
    fn check(value: &serde_json::Value, version: u32) -> Result<(), String> {
        let styles = version >= 10;
        let alignment = version >= 11;
        let font = version >= 12;
        let size = version >= 13;
        let color = version >= 14;
        let underline = version >= 15;
        let outline = version >= 16;
        let shadow = version >= 17;
        match value {
            serde_json::Value::Object(object) => {
                if object.get("kind").and_then(serde_json::Value::as_str) == Some("caption") {
                    let field = object.get("alignment");
                    if field.is_some() != alignment || field.is_some_and(serde_json::Value::is_null)
                    {
                        return Err("Caption alignment is required in v11–19 and forbidden in v1–10, including history.".into());
                    }
                    if let Some(runs) = object.get("runs").and_then(serde_json::Value::as_array) {
                        for run in runs {
                            if run.get("shadow").is_some() != shadow
                                || (shadow && !run["shadow"].is_boolean())
                            {
                                return Err("Caption shadow is required as a boolean in v17–19 and forbidden in v1–16, including history.".into());
                            }
                            if run.get("outline").is_some() != outline
                                || (outline && !run["outline"].is_boolean())
                            {
                                return Err("Caption outline is required as a boolean in v16–19 and forbidden in v1–15, including history.".into());
                            }
                            if run.get("underline").is_some() != underline
                                || (underline && !run["underline"].is_boolean())
                            {
                                return Err("Caption underline is required as a boolean in v15–19 and forbidden in v1–14, including history.".into());
                            }
                            if run.get("color").is_some() != color {
                                return Err("Caption color is required in v14–19 and forbidden in v1–13, including history.".into());
                            }
                            if run.get("size_pt").is_some() != size {
                                return Err("Caption size_pt is required in v13–19 and forbidden in v1–12, including history.".into());
                            }
                            if run.get("font").is_some() != font {
                                return Err("Caption font is required in v12–19 and forbidden in v1–11, including history.".into());
                            }
                            for field in ["weight", "style"] {
                                let present = run.get(field).is_some();
                                if present != styles || (present && run[field].is_null()) {
                                    return Err("Caption weight/style are required in v10–19 and forbidden in v1–9, including history.".into());
                                }
                            }
                        }
                    }
                }
                for child in object.values() {
                    check(child, version)?;
                }
            }
            serde_json::Value::Array(values) => {
                for child in values {
                    check(child, version)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    check(
        &parse(bytes, "document or draft")?,
        earlier(Ok(format)).unwrap_or(FORMAT_VERSION),
    )
}

/// Caption variants are forbidden in all earlier versions, including history-only states.
pub(super) fn refuse_earlier_captions(
    format: Version,
    parts: &DocumentParts,
) -> Result<(), String> {
    if matches!(
        format,
        Version::Current
            | Version::ThirtyFive
            | Version::ThirtySix
            | Version::ThirtyFour
            | Version::ThirtyThree
            | Version::ThirtyTwo
            | Version::ThirtyOne
            | Version::Thirty
            | Version::TwentyNine
            | Version::TwentyEight
            | Version::TwentySeven
            | Version::TwentySix
            | Version::TwentyFive
            | Version::TwentyFour
            | Version::TwentyThree
            | Version::TwentyTwo
            | Version::TwentyOne
            | Version::Twenty
            | Version::Nineteen
            | Version::Eighteen
            | Version::Seventeen
            | Version::Sixteen
            | Version::Fifteen
            | Version::Fourteen
            | Version::Thirteen
            | Version::Twelve
            | Version::Eleven
            | Version::Ten
            | Version::Nine
            | Version::Eight
    ) {
        return Ok(());
    }
    let caption = |object: &SceneObject| matches!(object, SceneObject::Caption(_));
    if parts.objects.iter().any(|(_, object)| caption(object))
        || parts.undo.iter().chain(&parts.redo).any(|change| {
            change.objects.iter().any(|(_, state)| {
                state.before.as_ref().is_some_and(caption)
                    || state.after.as_ref().is_some_and(caption)
            })
        })
    {
        return Err("Captions require file format version 8.".into());
    }
    Ok(())
}
