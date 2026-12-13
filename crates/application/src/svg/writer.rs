//! The markup of a drawing. Number formatting and escaping are decided here, and the text of every
//! element is written by this module or by the caption module (`caption.rs`), through them. Each
//! element is one line, in document order, with no ids, classes, styles or data attributes, so one
//! layout always writes the same bytes.

use std::collections::BTreeMap;

use super::caption;
use super::font;
use super::geometry::{self, PathStep, Pattern, Point, Stroke};
use super::label::{AtomLabel, ChunkAnchor, LabelDot, LabelRun};
use super::orbital::{OrbitalMark, PathFill};
use super::symbol::SymbolMark;
use super::{DrawingLayout, GraphicMark, InstanceLayout, ObjectLayout, ViewBox};
use crate::contract::{GraphicDashDto, GraphicStyleDto, ImageCropView};
use crate::{DocumentView, ImageOrientationView, SceneObjectView};

/// The dash lengths of a dashed and a dotted line, in pt, as the canvas draws them (`DASHES`).
const DASHED: &str = "2.5 2";
const DOTTED: &str = "0.1 2.2";
/// The dash and gap of a measurement connector, in pt (P37 S3b, lead decision D1). They are fixed
/// and not scaled by any width.
const MEASUREMENT_DASH: &str = "3 2";
/// A dashed graphic's dash and gap, in multiples of its line width (P36 S2a; Chemifree policy, not
/// a canvas rule).
const GRAPHIC_DASH_ON: f64 = 3.0;
const GRAPHIC_DASH_OFF: f64 = 2.0;
/// A dotted graphic's gap, in multiples of its line width. Its dash has zero length, so the round
/// cap draws a dot.
const GRAPHIC_DOT_GAP: f64 = 2.0;
/// The shortest non-zero dash or gap, in pt. A dotted graphic's zero-length dash is not raised
/// to it.
const GRAPHIC_DASH_FLOOR_PT: f64 = 0.5;

/// A number as the drawing writes it: rounded to the hundredth, in its shortest form, and `0` for
/// zero whatever its sign.
///
/// # Panics
///
/// Panics if `value` is not finite, in debug and release builds alike, so that a non-finite
/// number stops the drawing instead of being written as `NaN` or `inf`. A view built from a
/// `Document` never holds a non-finite number: every position is a `Point`, which `Point::new`
/// keeps finite and within `MAX_COORDINATE`; every document's settings have passed
/// `Settings::validate`; and the layout checks that a length is not zero before dividing by it.
/// `render_drawing` is public and takes any `DocumentView`, including one whose fields a caller
/// has changed, so such a field still reaches this panic.
pub(super) fn number(value: f64) -> String {
    assert!(
        value.is_finite(),
        "a drawing number must be finite, got {value}"
    );
    let rounded = geometry::round2(value);
    if rounded == 0.0 {
        "0".to_owned()
    } else {
        format!("{rounded}")
    }
}

/// Escapes `text` for element content or an attribute value. A character that XML 1.0 forbids is
/// dropped, because not even a character reference can write it.
pub(super) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    escape_into(&mut escaped, text);
    escaped
}

/// Appends `text` to `out`, escaped as `escape` escapes it. Text that needs no change is copied in
/// runs, so a long text costs one copy and no intermediate string.
fn escape_into(out: &mut String, text: &str) {
    let mut run_start = 0;
    for (index, character) in text.char_indices() {
        let replacement = match character {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            other if is_xml_char(other) => continue,
            // A character XML 1.0 forbids is dropped: nothing replaces it.
            _ => "",
        };
        out.push_str(&text[run_start..index]);
        out.push_str(replacement);
        run_start = index + character.len_utf8();
    }
    out.push_str(&text[run_start..]);
}

/// Whether XML 1.0 allows `character` in a document, as its `Char` production (section 2.2) does:
/// tab, line feed and carriage return, plus every code point from U+0020 to U+10FFFF except the
/// surrogates, U+FFFE and U+FFFF.
fn is_xml_char(character: char) -> bool {
    matches!(
        u32::from(character),
        0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
    )
}

/// The points of a polyline or polygon: `x,y` pairs separated by spaces.
fn point_list(points: &[Point]) -> String {
    let pairs: Vec<String> = points
        .iter()
        .map(|point| format!("{},{}", number(point.x), number(point.y)))
        .collect();
    pairs.join(" ")
}

/// The data of a path of steps: `M` to start, `Q` for a curve, and `T` to continue it smoothly.
fn path_data(steps: &[PathStep]) -> String {
    let parts: Vec<String> = steps
        .iter()
        .map(|step| match step {
            PathStep::Move(point) => format!("M {} {}", number(point.x), number(point.y)),
            PathStep::Curve { control, end } => format!(
                "Q {} {} {} {}",
                number(control.x),
                number(control.y),
                number(end.x),
                number(end.y)
            ),
            PathStep::Smooth(point) => format!("T {} {}", number(point.x), number(point.y)),
        })
        .collect();
    parts.join(" ")
}

/// The data of hash stripes: each stripe is a move and a line, and they share one path.
fn stripes_data(segments: &[(Point, Point)]) -> String {
    let parts: Vec<String> = segments
        .iter()
        .map(|(from, to)| {
            format!(
                "M {} {} L {} {}",
                number(from.x),
                number(from.y),
                number(to.x),
                number(to.y)
            )
        })
        .collect();
    parts.join(" ")
}

/// The data of a cubic Bézier: `M` to its start, then `C` to its two controls and its end.
///
/// # Panics
///
/// Panics unless `points` holds exactly four points, as `graphic_marks` stores them.
fn cubic_data(points: &[Point]) -> String {
    let &[start, first, second, end] = points else {
        panic!("a cubic stores four points, found {}", points.len());
    };
    format!(
        "M {} {} C {} {} {} {} {} {}",
        number(start.x),
        number(start.y),
        number(first.x),
        number(first.y),
        number(second.x),
        number(second.y),
        number(end.x),
        number(end.y)
    )
}

/// One stroke as an element: a line with its dash, a polyline, a filled polygon with no outline,
/// the stripes of a hashed wedge, or a wave.
fn stroke_element(stroke: &Stroke) -> String {
    match stroke {
        Stroke::Line {
            x1,
            y1,
            x2,
            y2,
            pattern,
        } => {
            let dash = match pattern {
                Pattern::Solid => String::new(),
                Pattern::Dashed => format!(r#" stroke-dasharray="{DASHED}""#),
                Pattern::Dotted => format!(r#" stroke-dasharray="{DOTTED}""#),
            };
            format!(
                r#"<line x1="{}" y1="{}" x2="{}" y2="{}"{dash}/>"#,
                number(*x1),
                number(*y1),
                number(*x2),
                number(*y2)
            )
        }
        Stroke::Polyline { points } => format!(r#"<polyline points="{}"/>"#, point_list(points)),
        Stroke::Polygon { points } => format!(
            r##"<polygon points="{}" fill="#000000" stroke="none"/>"##,
            point_list(points)
        ),
        Stroke::Stripes { segments } => format!(
            r#"<path d="{}" stroke-linecap="butt"/>"#,
            stripes_data(segments)
        ),
        Stroke::Wave {
            from,
            to,
            half_waves,
            amplitude,
        } => format!(
            r#"<path d="{}"/>"#,
            path_data(&geometry::wave_steps(*from, *to, *half_waves, *amplitude))
        ),
    }
}

/// The `text-anchor` value of a chunk's anchor.
fn anchor_value(anchor: ChunkAnchor) -> &'static str {
    match anchor {
        ChunkAnchor::Start => "start",
        ChunkAnchor::Middle => "middle",
    }
}

/// One chunk of text as a text element anchored at (`x`, `y`) (`ChunkText`). Each run is a `tspan`
/// whose `dy` is its shift less the shift of the run before it, since SVG shifts are relative; a
/// zero `dy` is left out.
fn chunk_text(x: f64, y: f64, anchor: ChunkAnchor, runs: &[LabelRun]) -> String {
    let mut tspans: Vec<String> = Vec::new();
    let mut previous = 0.0;
    for item in runs {
        let shift = geometry::round2(item.shift);
        let step = shift - previous;
        previous = shift;
        let dy = if geometry::round2(step) == 0.0 {
            String::new()
        } else {
            format!(r#" dy="{}""#, number(step))
        };
        tspans.push(format!(
            r#"<tspan{dy} font-size="{}" font-weight="{}">{}</tspan>"#,
            number(item.size),
            item.weight,
            escape(&item.text)
        ));
    }
    format!(
        r##"<text x="{}" y="{}" text-anchor="{}" dominant-baseline="central" xml:space="preserve">{}</text>"##,
        number(x),
        number(y),
        anchor_value(anchor),
        tspans.concat()
    )
}

/// The main text of one atom's label, centred at `at`: its symbol with any hydrogens, isotope and
/// charge. The marks and radical dots of the label are written by `label_elements`.
fn text_element(at: Point, label: &AtomLabel) -> String {
    chunk_text(at.x + label.x, at.y, ChunkAnchor::Middle, &label.runs)
}

/// One radical dot as a circle of its radius, centred at `at` plus the dot's offset. A hollow dot
/// is a ring with no fill and a stroke of `round(radius * 3 / 7)`, as `AtomMark` draws it in
/// `structure-canvas.tsx`; a filled dot takes the fill of its label group.
fn dot_element(at: Point, dot: &LabelDot) -> String {
    let centre = format!(
        r#"cx="{}" cy="{}" r="{}""#,
        number(at.x + dot.dx),
        number(at.y + dot.dy),
        number(dot.radius)
    );
    if dot.hollow {
        format!(
            r##"<circle {centre} fill="none" stroke="#000000" stroke-width="{}"/>"##,
            number(dot.radius * 3.0 / 7.0)
        )
    } else {
        format!("<circle {centre}/>")
    }
}

/// The elements of one atom's label in paint order, as `AtomMark` in `structure-canvas.tsx` paints
/// them: the main text, then each mark, then each radical dot.
fn label_elements(at: Point, label: &AtomLabel) -> Vec<String> {
    let mut elements = vec![text_element(at, label)];
    for mark in &label.marks {
        elements.push(chunk_text(
            at.x + mark.x,
            at.y + mark.y,
            mark.anchor,
            &mark.runs,
        ));
    }
    for dot in &label.dots {
        elements.push(dot_element(at, dot));
    }
    elements
}

/// One instance as a group: its drawn bonds' strokes in the order of `view.bonds`, in a group with
/// the stroke style, and its drawn labels in the order of `view.atoms` (a hidden Et terminal and
/// its bonds have none), each with its marks and radical dots
/// (`label_elements`), in a group with the label font. A group is written only when it has
/// something in it.
fn instance_block(view: &DocumentView, instance: &InstanceLayout, family: &str) -> Vec<String> {
    let strokes: Vec<String> = view
        .bonds
        .iter()
        .filter_map(|bond| instance.bonds.get(&bond.id))
        .flatten()
        .map(stroke_element)
        .collect();
    let label_markup: Vec<String> = view
        .atoms
        .iter()
        .filter_map(|atom| {
            let label = instance.labels.get(&atom.id)?;
            let at = instance.atoms.get(&atom.id)?;
            Some(label_elements(*at, label))
        })
        .flatten()
        .collect();
    let mut lines = vec!["<g>".to_owned()];
    if !strokes.is_empty() {
        lines.push(format!(
            r##"<g fill="none" stroke="#000000" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">"##,
            number(view.settings.line_width_pt)
        ));
        lines.extend(strokes);
        lines.push("</g>".to_owned());
    }
    if !label_markup.is_empty() {
        lines.push(format!(r##"<g fill="#000000" font-family="{family}">"##));
        lines.extend(label_markup);
        lines.push("</g>".to_owned());
    }
    lines.push("</g>".to_owned());
    lines
}

/// The dash attributes of a graphic's strokes, with a leading space, or empty for solid. `width` is
/// the layout's effective width, before rounding. The dash offset is 0 from each element's own
/// start, so no offset is written.
fn graphic_dash(dash: GraphicDashDto, width: f64) -> String {
    let length = |multiple: f64| number((multiple * width).max(GRAPHIC_DASH_FLOOR_PT));
    match dash {
        GraphicDashDto::Solid => String::new(),
        GraphicDashDto::Dashed => format!(
            r#" stroke-dasharray="{} {}" stroke-linecap="butt""#,
            length(GRAPHIC_DASH_ON),
            length(GRAPHIC_DASH_OFF)
        ),
        GraphicDashDto::Dotted => format!(r#" stroke-dasharray="0 {}""#, length(GRAPHIC_DOT_GAP)),
    }
}

/// How one graphic paints its marks: the colour of its stroke, the fill of its closed marks and the
/// dash of its strokes.
struct MarkPaint<'a> {
    /// The group's stroke and a head's fill: the stored colour, or the caption `DEFAULT_COLOR`.
    color: &'a str,
    /// A rectangle, ellipse or polygon mark's ` fill="…"` attribute, or empty to keep the group's
    /// `fill="none"`.
    fill: String,
    /// The dash of every mark except a head and an open head, as `graphic_dash` writes it.
    dash: String,
}

impl<'a> MarkPaint<'a> {
    /// The paint of a graphic with stroke width `width` and its stored `style`, if it has one.
    fn new(width: f64, style: Option<&'a GraphicStyleDto>) -> Self {
        Self {
            color: style
                .and_then(|style| style.color.as_deref())
                .unwrap_or(caption::DEFAULT_COLOR),
            fill: style
                .and_then(|style| style.fill.as_deref())
                .map_or_else(String::new, |fill| format!(r#" fill="{}""#, escape(fill))),
            dash: style.map_or_else(String::new, |style| graphic_dash(style.dash, width)),
        }
    }
}

/// One graphic as a group with the canvas's stroke style (`SceneGraphic`, `scene-graphic.tsx`,
/// which paints this layout): one element per mark, in paint order. The group's fill is none, so a
/// mark is an outline unless it sets its own fill. A stored colour replaces the group's stroke and
/// a head's fill, a stored dash applies to each stroke, and a stored fill paints a rectangle,
/// ellipse or polygon. A null style draws black and solid.
fn graphic_block(
    width: f64,
    style: Option<&GraphicStyleDto>,
    marks: &[GraphicMark],
) -> Vec<String> {
    let paint = MarkPaint::new(width, style);
    let mut lines = vec![format!(
        r##"<g fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">"##,
        escape(paint.color),
        number(width)
    )];
    lines.extend(marks.iter().map(|mark| mark_element(mark, &paint)));
    lines.push("</g>".to_owned());
    lines
}

/// One mark of a graphic as one element. A head is filled with the graphic's colour, as the canvas
/// fills it (`structure-canvas.tsx:1204`), and an open head takes its stroke from the group. A line
/// and a cubic take the dash, and so does a rectangle, ellipse or polygon, which also takes the
/// fill. A head, open or closed, is never dashed.
fn mark_element(mark: &GraphicMark, paint: &MarkPaint<'_>) -> String {
    let fill = &paint.fill;
    let dash = &paint.dash;
    match mark {
        GraphicMark::Line { x1, y1, x2, y2 } => format!(
            r#"<line x1="{}" y1="{}" x2="{}" y2="{}"{dash}/>"#,
            number(*x1),
            number(*y1),
            number(*x2),
            number(*y2)
        ),
        GraphicMark::Head { points } => format!(
            r#"<polygon points="{}" fill="{}"/>"#,
            point_list(points),
            escape(paint.color)
        ),
        GraphicMark::OpenHead { points } => {
            format!(r#"<polyline points="{}"/>"#, point_list(points))
        }
        GraphicMark::Rect {
            x,
            y,
            width,
            height,
        } => format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}"{fill}{dash}/>"#,
            number(*x),
            number(*y),
            number(*width),
            number(*height)
        ),
        GraphicMark::Ellipse { cx, cy, rx, ry } => format!(
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}"{fill}{dash}/>"#,
            number(*cx),
            number(*cy),
            number(*rx),
            number(*ry)
        ),
        GraphicMark::Polygon { points } => {
            format!(r#"<polygon points="{}"{fill}{dash}/>"#, point_list(points))
        }
        GraphicMark::Cubic { points } => format!(r#"<path d="{}"{dash}/>"#, cubic_data(points)),
    }
}

/// One symbol as a group with butt caps: each line and circle stroked at its own width in the
/// symbol's colour, each dot filled with it. A null colour draws the caption `DEFAULT_COLOR`.
fn symbol_block(marks: &[SymbolMark], color: Option<&str>) -> Vec<String> {
    let paint = escape(color.unwrap_or(caption::DEFAULT_COLOR));
    let mut lines = vec![format!(
        r#"<g fill="none" stroke="{paint}" stroke-linecap="butt">"#
    )];
    for mark in marks {
        lines.push(match mark {
            SymbolMark::Line {
                x1,
                y1,
                x2,
                y2,
                width,
            } => format!(
                r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke-width="{}"/>"#,
                number(*x1),
                number(*y1),
                number(*x2),
                number(*y2),
                number(*width)
            ),
            SymbolMark::Circle { cx, cy, r, width } => format!(
                r#"<circle cx="{}" cy="{}" r="{}" stroke-width="{}"/>"#,
                number(*cx),
                number(*cy),
                number(*r),
                number(*width)
            ),
            SymbolMark::Dot { cx, cy, r } => format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="{paint}" stroke="none"/>"#,
                number(*cx),
                number(*cy),
                number(*r)
            ),
        });
    }
    lines.push("</g>".to_owned());
    lines
}

/// One orbital as a group with round joins: each part stroked 1 pt in the orbital's colour and
/// filled with none, that colour (solid) or its 30% tint. A null colour draws the caption
/// `DEFAULT_COLOR`.
fn orbital_block(marks: &[OrbitalMark], color: Option<&str>) -> Vec<String> {
    let base = color.unwrap_or(caption::DEFAULT_COLOR);
    let paint = escape(base);
    let tint = escape(&super::orbital::tint(base));
    let mut lines = vec![format!(r#"<g stroke="{paint}" stroke-linejoin="round">"#)];
    for mark in marks {
        lines.push(match mark {
            OrbitalMark::Path { d, fill, width } => {
                let fill = match fill {
                    PathFill::None => "none",
                    PathFill::Solid => paint.as_str(),
                    PathFill::Tint => tint.as_str(),
                };
                format!(
                    r#"<path d="{}" fill="{fill}" stroke-width="{}"/>"#,
                    escape(d),
                    number(*width)
                )
            }
        });
    }
    lines.push("</g>".to_owned());
    lines
}

/// One geometry object (P37 S2a2) as a graphic group with round caps and joins: each mark
/// stroked `GEOMETRY_STROKE_PT` wide in the object's colour, unfilled and undashed. A null
/// colour draws the caption `DEFAULT_COLOR`.
fn geometry_block(marks: &[GraphicMark], color: Option<&str>) -> Vec<String> {
    let style = GraphicStyleDto {
        color: color.map(str::to_owned),
        dash: GraphicDashDto::Solid,
        fill: None,
    };
    graphic_block(super::scene::GEOMETRY_STROKE_PT, Some(&style), marks)
}

/// One measurement (P37 S3b) as a group: its connector as ONE dashed polyline through the ends of
/// its line marks in order, so the dash does not restart at a vertex, `MEASUREMENT_STROKE_PT` wide
/// with butt caps and round joins; then its label as one `text` element centred on `anchor`, with
/// its baseline at `caption::centred_baseline`, in the document's label font and size, upright and
/// in the normal weight. A null colour draws the caption `DEFAULT_COLOR`.
fn measurement_block(
    marks: &[GraphicMark],
    anchor: Point,
    text: &str,
    color: Option<&str>,
    family: &str,
    size: f64,
) -> Vec<String> {
    let paint = color.unwrap_or(caption::DEFAULT_COLOR);
    let points = super::scene::connector_points(marks);
    let mut lines = vec!["<g>".to_owned()];
    if points.len() >= 2 {
        lines.push(format!(
            r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="{}" stroke-dasharray="{MEASUREMENT_DASH}" stroke-linecap="butt" stroke-linejoin="round"/>"#,
            point_list(&points),
            escape(paint),
            number(super::scene::MEASUREMENT_STROKE_PT)
        ));
    }
    lines.push(format!(
        r#"<text x="{}" y="{}" text-anchor="middle" xml:space="preserve" font-family="{family}" font-size="{}" font-weight="normal" font-style="normal" fill="{}">{}</text>"#,
        number(anchor.x),
        number(caption::centred_baseline(anchor.y, size)),
        number(size),
        escape(paint),
        escape(text)
    ));
    lines.push("</g>".to_owned());
    lines
}

/// Each instance of `instances` by its id, so that an object finds its instance in one lookup. An
/// id that two instances hold keeps the first, as a search in layout order would find it.
fn instance_index(instances: &[InstanceLayout]) -> BTreeMap<&str, &InstanceLayout> {
    let mut index = BTreeMap::new();
    for instance in instances {
        index.entry(instance.instance.as_str()).or_insert(instance);
    }
    index
}

/// The stored bytes of one image object: its MIME type, base64 text and pixel size.
#[derive(Clone, Copy)]
struct ImageAsset<'a> {
    mime: &'a str,
    base64: &'a str,
    pixel_width: u32,
    pixel_height: u32,
}

/// The asset of each image object of `view`, by its id. One pass over the scene indexes them all.
/// An id that two image objects hold keeps the first, as a search in scene order would find it.
fn image_index(view: &DocumentView) -> BTreeMap<&str, ImageAsset<'_>> {
    let mut images = BTreeMap::new();
    for object in &view.scene.objects {
        if let SceneObjectView::Image {
            id,
            mime_type,
            data_base64,
            pixel_width,
            pixel_height,
            ..
        } = object
        {
            images.entry(id.as_str()).or_insert(ImageAsset {
                mime: mime_type,
                base64: data_base64.as_str(),
                pixel_width: *pixel_width,
                pixel_height: *pixel_height,
            });
        }
    }
    images
}

/// The linear part [a, b, c, d] of the SVG `matrix` that draws the stored PNG with `orientation`:
/// mirrored left-right when `reflected`, then turned `quarter_turns` x 90 degrees clockwise (x
/// right, y down). `None` for the identity. `imagePaint` in apps/web/src/editor/scene-layout.ts
/// mirrors it.
fn orientation_matrix(orientation: ImageOrientationView) -> Option<[i8; 4]> {
    // Indexed by turns (counted modulo 4) times two, plus one when reflected.
    const MATRICES: [Option<[i8; 4]>; 8] = [
        None,
        Some([-1, 0, 0, 1]),
        Some([0, 1, -1, 0]),
        Some([0, -1, -1, 0]),
        Some([-1, 0, 0, -1]),
        Some([1, 0, 0, -1]),
        Some([0, -1, 1, 0]),
        Some([0, 1, 1, 0]),
    ];
    let turns = usize::from(orientation.quarter_turns % 4);
    MATRICES[turns * 2 + usize::from(orientation.reflected)]
}

/// The rectangle that one image's stored PNG fills, in pt, and the transform that maps it onto its
/// box. `transform` is the ` transform="matrix(...)"` attribute with its leading space, or empty
/// for the identity.
struct ImagePlacement {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    transform: String,
}

/// The placement of one image. A non-identity `orientation` draws the PNG in a local rectangle at
/// the origin, and the matrix maps that rectangle onto the box.
fn image_placement(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    orientation: ImageOrientationView,
) -> ImagePlacement {
    match orientation_matrix(orientation) {
        None => ImagePlacement {
            left: x,
            top: y,
            width,
            height,
            transform: String::new(),
        },
        Some([a, b, c, d]) => {
            // The box is rounded as `object_ink` (svg/scene.rs) rounds it, so the drawn PNG covers
            // exactly the rounded box that the view box holds.
            let left = geometry::round2(x);
            let top = geometry::round2(y);
            let box_width = geometry::round2(width);
            let box_height = geometry::round2(height);
            // The x row [a, c] and the y row [b, d] each hold one +1 or -1 and one 0. The PNG
            // origin lands on the left (top) edge of the box when that entry is +1, and on the
            // right (bottom) edge when it is -1.
            let e = if a + c > 0 { left } else { left + box_width };
            let f = if b + d > 0 { top } else { top + box_height };
            // The PNG is drawn in a local rectangle at the origin; an odd turn swaps its sides.
            let (drawn_width, drawn_height) = if orientation.quarter_turns % 2 == 1 {
                (box_height, box_width)
            } else {
                (box_width, box_height)
            };
            let transform = format!(
                r#" transform="matrix({a} {b} {c} {d} {} {})""#,
                number(e),
                number(f)
            );
            ImagePlacement {
                left: 0.0,
                top: 0.0,
                width: drawn_width,
                height: drawn_height,
                transform,
            }
        }
    }
}

/// One image as one element: its rectangle in pt, which the image fills
/// (`preserveAspectRatio="none"`), and its bytes as a data URL. The reference is `xlink:href`, the
/// form SVG 1.1 defines, so the root declares the `xlink` namespace when the drawing holds an image.
/// A non-identity `orientation` adds a `transform` that maps the stored PNG onto that rectangle.
fn image_element(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    orientation: ImageOrientationView,
    mime: &str,
    base64: &str,
) -> String {
    let placement = image_placement(x, y, width, height, orientation);
    let mut element = format!(
        r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none"{}"#,
        number(placement.left),
        number(placement.top),
        number(placement.width),
        number(placement.height),
        placement.transform
    );
    push_image_href(&mut element, mime, base64);
    element
}

/// A cropped image (P36 S5a): an `svg` viewport on the placement's rectangle whose `viewBox` is the
/// crop in stored-PNG pixels, holding the whole PNG at its pixel size, so only the crop fills the
/// rectangle and the rest is clipped, never re-encoded. A non-identity orientation wraps it in a
/// `g` with the placement's transform. No IDs. `imageCropPaint` in
/// apps/web/src/editor/scene-layout.ts mirrors it.
fn cropped_image_lines(
    placement: &ImagePlacement,
    crop: ImageCropView,
    asset: ImageAsset<'_>,
) -> Vec<String> {
    let grouped = !placement.transform.is_empty();
    let mut lines = Vec::new();
    if grouped {
        lines.push(format!("<g{}>", placement.transform));
    }
    lines.push(format!(
        r#"<svg x="{}" y="{}" width="{}" height="{}" viewBox="{} {} {} {}" preserveAspectRatio="none" overflow="hidden">"#,
        number(placement.left),
        number(placement.top),
        number(placement.width),
        number(placement.height),
        crop.x,
        crop.y,
        crop.width,
        crop.height
    ));
    let mut image = format!(
        r#"<image x="0" y="0" width="{}" height="{}" preserveAspectRatio="none""#,
        asset.pixel_width, asset.pixel_height
    );
    push_image_href(&mut image, asset.mime, asset.base64);
    lines.push(image);
    lines.push("</svg>".to_owned());
    if grouped {
        lines.push("</g>".to_owned());
    }
    lines
}

/// Appends an image element's `xlink:href` attribute, its stored bytes as a data URL, and the
/// element's closing `/>`. Escaping changes nothing in base64. It stays because `data_base64` is a
/// public field, and any other text must not break the attribute.
fn push_image_href(element: &mut String, mime: &str, base64: &str) {
    element.push_str(r#" xlink:href="data:"#);
    element.push_str(&escape(mime));
    element.push_str(";base64,");
    escape_into(element, base64);
    element.push_str("\"/>");
}

/// The whole drawing: the XML declaration, the root `svg` element with its size and view box, each
/// object in paint order, and the closing tag. One element per line, with a trailing newline. The
/// root declares the `xlink` namespace only when the drawing holds an image, so a drawing without
/// one keeps its bytes.
///
/// # Panics
///
/// Panics if `layout` names an instance that it does not list, or an image that `view` does not
/// hold. The layout is built from the same view, so either is a bug, not an input error.
pub(super) fn document(view: &DocumentView, layout: &DrawingLayout, view_box: ViewBox) -> String {
    let x = number(view_box.x);
    let y = number(view_box.y);
    let width = number(view_box.width);
    let height = number(view_box.height);
    let family = font::family(view.settings.label_font);
    let has_image = layout
        .objects
        .iter()
        .any(|object| matches!(object, ObjectLayout::Image { .. }));
    let xlink_namespace = if has_image {
        r##" xmlns:xlink="http://www.w3.org/1999/xlink""##
    } else {
        ""
    };
    let instances = instance_index(&layout.instances);
    let images = image_index(view);
    let mut lines = vec![
        r#"<?xml version="1.0" encoding="UTF-8"?>"#.to_owned(),
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg"{xlink_namespace} version="1.1" width="{width}pt" height="{height}pt" viewBox="{x} {y} {width} {height}">"##
        ),
    ];
    for object in &layout.objects {
        match object {
            ObjectLayout::Instance { id } => {
                let instance = instances
                    .get(id.as_str())
                    .copied()
                    .expect("an instance object names an instance the layout lists");
                lines.extend(instance_block(view, instance, family));
            }
            ObjectLayout::Graphic {
                width: stroke_width,
                marks,
                style,
                ..
            } => lines.extend(graphic_block(*stroke_width, style.as_ref(), marks)),
            ObjectLayout::Image {
                id,
                x: image_x,
                y: image_y,
                width: image_width,
                height: image_height,
                orientation,
                crop,
            } => {
                let asset = images
                    .get(id.as_str())
                    .copied()
                    .expect("the layout names only image objects of its view");
                match crop {
                    None => lines.push(image_element(
                        *image_x,
                        *image_y,
                        *image_width,
                        *image_height,
                        *orientation,
                        asset.mime,
                        asset.base64,
                    )),
                    Some(crop) => {
                        let placement = image_placement(
                            *image_x,
                            *image_y,
                            *image_width,
                            *image_height,
                            *orientation,
                        );
                        lines.extend(cropped_image_lines(&placement, *crop, asset));
                    }
                }
            }
            ObjectLayout::Caption(caption) => lines.extend(caption::caption_markup(caption)),
            ObjectLayout::Symbol { marks, color, .. } => {
                lines.extend(symbol_block(marks, color.as_deref()));
            }
            ObjectLayout::Orbital { marks, color, .. } => {
                lines.extend(orbital_block(marks, color.as_deref()));
            }
            ObjectLayout::Geometry { marks, color, .. } => {
                lines.extend(geometry_block(marks, color.as_deref()));
            }
            ObjectLayout::Measurement {
                marks,
                anchor,
                text,
                color,
                ..
            } => lines.extend(measurement_block(
                marks,
                *anchor,
                text,
                color.as_deref(),
                family,
                view.settings.label_size_pt,
            )),
        }
    }
    lines.push("</svg>".to_owned());
    let mut content = lines.join("\n");
    content.push('\n');
    content
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg::ADVANCE_TABLE_ID;
    use crate::svg::geometry::LabelBox;
    use crate::svg::label::LabelRun;
    use crate::{
        CarbonLabelsDto, DisplayUnitDto, LabelFontDto, LabelStyleDto, LabelWeightDto, MoleculeView,
        PositionView, SceneView, SelectionDto, SettingsDto, StereoView,
    };

    fn run(text: &str, size: f64, shift: f64, weight: u16) -> LabelRun {
        LabelRun {
            text: text.to_owned(),
            size,
            shift,
            weight,
        }
    }

    #[test]
    fn number_writes_the_hundredth_in_shortest_form_and_no_zero_sign() {
        assert_eq!(number(2.0), "2");
        assert_eq!(number(2.5), "2.5");
        assert_eq!(
            number(-0.004),
            "0",
            "a value that rounds to zero is written as 0"
        );
        assert_eq!(
            number(-0.025),
            "-0.02",
            "JavaScript's Math.round sends -2.5 to -2"
        );
        assert_eq!(number(0.1 + 0.2), "0.3");
    }

    #[test]
    fn escape_replaces_the_four_markup_characters() {
        assert_eq!(escape("[A&B]<\"x\">"), "[A&amp;B]&lt;&quot;x&quot;&gt;");
    }

    #[test]
    fn escape_drops_characters_xml_1_0_forbids_and_keeps_legal_text() {
        let text = "a\u{1}b\u{FFFE}\u{FFFF}c & <d> \"e\"\t\n\r";
        assert_eq!(
            escape(text),
            "abc &amp; &lt;d&gt; &quot;e&quot;\t\n\r",
            "U+0001, U+FFFE and U+FFFF are dropped; escapes, tab, line feed and carriage return are kept"
        );

        let bounds = LabelBox {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
        let label = AtomLabel {
            x: 0.0,
            runs: vec![run(text, 12.0, 0.0, 400)],
            chunk_box: bounds,
            bounds,
            marks: Vec::new(),
            dots: Vec::new(),
        };
        let fragment = text_element(Point { x: 0.0, y: 0.0 }, &label);
        roxmltree::Document::parse(&fragment).unwrap_or_else(|error| {
            panic!("the rendered label is not well-formed XML: {error}\n{fragment}")
        });
    }

    #[test]
    fn dashed_and_dotted_lines_carry_the_canvas_dash_lengths() {
        let line = |pattern| Stroke::Line {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 0.0,
            pattern,
        };
        assert_eq!(
            stroke_element(&line(Pattern::Solid)),
            r#"<line x1="0" y1="0" x2="10" y2="0"/>"#
        );
        assert_eq!(
            stroke_element(&line(Pattern::Dashed)),
            r#"<line x1="0" y1="0" x2="10" y2="0" stroke-dasharray="2.5 2"/>"#
        );
        assert_eq!(
            stroke_element(&line(Pattern::Dotted)),
            r#"<line x1="0" y1="0" x2="10" y2="0" stroke-dasharray="0.1 2.2"/>"#
        );
    }

    #[test]
    fn a_label_writes_each_run_shifted_from_the_one_before() {
        let bounds = LabelBox {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
        let label = AtomLabel {
            x: 1.5,
            runs: vec![
                run("13", 8.0, -5.0, 400),
                run("C", 12.0, 0.0, 500),
                run("+", 8.0, -5.0, 400),
            ],
            chunk_box: bounds,
            bounds,
            marks: Vec::new(),
            dots: Vec::new(),
        };
        assert_eq!(
            text_element(Point { x: 10.0, y: 20.0 }, &label),
            r#"<text x="11.5" y="20" text-anchor="middle" dominant-baseline="central" xml:space="preserve"><tspan dy="-5" font-size="8" font-weight="400">13</tspan><tspan dy="5" font-size="12" font-weight="500">C</tspan><tspan dy="-5" font-size="8" font-weight="400">+</tspan></text>"#
        );
    }

    /// The base64 text of the image tests. It has `+`, `/` and padding, so an alphabet change or a
    /// dropped `=` changes the output. The writer never decodes it, so it need not be a real PNG.
    const IMAGE_BASE64: &str = "iVBORw0KGgoA+/8=";

    /// The scene object and the layout object of an image `img1`: 30 pt by 40 pt, at (10, 20) pt.
    fn image_pair() -> (SceneObjectView, ObjectLayout) {
        let scene_object = SceneObjectView::Image {
            id: "img1".to_owned(),
            parent: None,
            mime_type: "image/png",
            data_base64: IMAGE_BASE64.to_owned(),
            origin: PositionView { x: 10.0, y: 20.0 },
            size_pt: PositionView { x: 30.0, y: 40.0 },
            orientation: ImageOrientationView {
                quarter_turns: 0,
                reflected: false,
            },
            crop: None,
            pixel_width: 1,
            pixel_height: 1,
        };
        let layout_object = ObjectLayout::Image {
            id: "img1".to_owned(),
            x: 10.0,
            y: 20.0,
            width: 30.0,
            height: 40.0,
            orientation: ImageOrientationView {
                quarter_turns: 0,
                reflected: false,
            },
            crop: None,
        };
        (scene_object, layout_object)
    }

    /// A view whose scene is `scene_objects` alone, with the default label settings.
    fn view_with(scene_objects: Vec<SceneObjectView>) -> DocumentView {
        DocumentView {
            fragment_displays: Vec::new(),
            abbreviations: Vec::new(),
            id: "d1".to_owned(),
            title: "Untitled".to_owned(),
            revision: 0,
            atoms: Vec::new(),
            bonds: Vec::new(),
            molecule: MoleculeView { id: "m1" },
            scene: SceneView {
                pages: Vec::new(),
                instances: Vec::new(),
                roots: Vec::new(),
                objects: scene_objects,
                references: Vec::new(),
            },
            selection: SelectionDto::default(),
            settings: SettingsDto {
                bond_length_pt: 30.0,
                line_width_pt: 1.2,
                label_font: LabelFontDto::SansSerif,
                label_weight: LabelWeightDto::Normal,
                label_style: LabelStyleDto::Normal,
                label_underline: false,
                label_outline: false,
                label_shadow: false,
                label_size_pt: 12.0,
                carbon_labels: CarbonLabelsDto::Default,
                display_unit: DisplayUnitDto::Pt,
            },
            page_setup: None,
            stereo: StereoView::default(),
        }
    }

    /// The drawing of `objects` over `view_with(scene_objects)`, in a 100 pt square view box. The
    /// writer takes a graphic's marks from its layout object and an image's bytes from the view.
    fn drawing(scene_objects: Vec<SceneObjectView>, objects: Vec<ObjectLayout>) -> String {
        let layout = DrawingLayout {
            table: ADVANCE_TABLE_ID,
            instances: Vec::new(),
            objects,
        };
        let view_box = ViewBox {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        document(&view_with(scene_objects), &layout, view_box)
    }

    /// A straight line from (0, 0) to (10, 0) pt.
    fn straight_line() -> GraphicMark {
        GraphicMark::Line {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 0.0,
        }
    }

    #[test]
    fn each_graphic_shape_writes_its_documented_element() {
        const GROUP: &str = r##"<g fill="none" stroke="#000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">"##;
        let at = |x: f64, y: f64| Point { x, y };
        let shapes = [
            (straight_line(), r#"<line x1="0" y1="0" x2="10" y2="0"/>"#),
            (
                GraphicMark::Rect {
                    x: 1.0,
                    y: 2.0,
                    width: 30.0,
                    height: 40.0,
                },
                r#"<rect x="1" y="2" width="30" height="40"/>"#,
            ),
            (
                GraphicMark::Ellipse {
                    cx: 5.0,
                    cy: 6.0,
                    rx: 7.0,
                    ry: 8.0,
                },
                r#"<ellipse cx="5" cy="6" rx="7" ry="8"/>"#,
            ),
            (
                GraphicMark::Polygon {
                    points: vec![at(0.0, 0.0), at(10.0, 0.0), at(5.0, 8.0)],
                },
                r#"<polygon points="0,0 10,0 5,8"/>"#,
            ),
            (
                GraphicMark::Cubic {
                    points: vec![at(0.0, 0.0), at(10.0, 0.0), at(20.0, 10.0), at(30.0, 10.0)],
                },
                r#"<path d="M 0 0 C 10 0 20 10 30 10"/>"#,
            ),
        ];
        for (mark, element) in shapes {
            assert_eq!(
                graphic_block(1.5, None, std::slice::from_ref(&mark)),
                [GROUP, element, "</g>"],
                "{mark:?} is one element in a group with the stroke style"
            );
        }

        let polygon = mark_element(
            &GraphicMark::Polygon {
                points: vec![at(0.0, 0.0), at(10.0, 0.0), at(5.0, 8.0)],
            },
            &MarkPaint::new(1.0, None),
        );
        assert!(
            !polygon.contains(" fill="),
            "a polygon sets no fill of its own, so the group's fill none applies: {polygon}"
        );

        let arrow = [
            straight_line(),
            GraphicMark::Head {
                points: vec![at(10.0, 0.0), at(4.0, 3.0), at(4.0, -3.0)],
            },
        ];
        assert_eq!(
            graphic_block(1.5, None, &arrow),
            [
                GROUP,
                r#"<line x1="0" y1="0" x2="10" y2="0"/>"#,
                r##"<polygon points="10,0 4,3 4,-3" fill="#000000"/>"##,
                "</g>",
            ],
            "an arrow is its shaft, then its head, which sets its own black fill"
        );
    }

    #[test]
    fn an_image_writes_its_base64_verbatim_with_xlink_href() {
        let (scene_object, layout_object) = image_pair();
        let content = drawing(vec![scene_object], vec![layout_object]);
        assert_eq!(
            content.lines().find(|line| line.starts_with("<image")),
            Some(
                r#"<image x="10" y="20" width="30" height="40" preserveAspectRatio="none" xlink:href="data:image/png;base64,iVBORw0KGgoA+/8="/>"#
            ),
            "the data URI is the stored base64 unchanged, the image fills its rectangle, and the reference is xlink:href"
        );
    }

    #[test]
    fn two_images_keep_their_own_base64() {
        let image = |id: &str, base64: &str, x: f64| {
            let scene_object = SceneObjectView::Image {
                id: id.to_owned(),
                parent: None,
                mime_type: "image/png",
                data_base64: base64.to_owned(),
                origin: PositionView { x, y: 0.0 },
                size_pt: PositionView { x: 10.0, y: 10.0 },
                orientation: ImageOrientationView {
                    quarter_turns: 0,
                    reflected: false,
                },
                crop: None,
                pixel_width: 1,
                pixel_height: 1,
            };
            let layout_object = ObjectLayout::Image {
                id: id.to_owned(),
                x,
                y: 0.0,
                width: 10.0,
                height: 10.0,
                orientation: ImageOrientationView {
                    quarter_turns: 0,
                    reflected: false,
                },
                crop: None,
            };
            (scene_object, layout_object)
        };
        let (first_object, first_layout) = image("img1", "AAAA", 0.0);
        let (second_object, second_layout) = image("img2", "BBBB", 20.0);
        let content = drawing(
            vec![first_object, second_object],
            vec![first_layout, second_layout],
        );
        let images: Vec<&str> = content
            .lines()
            .filter(|line| line.starts_with("<image"))
            .collect();
        assert_eq!(
            images,
            [
                r#"<image x="0" y="0" width="10" height="10" preserveAspectRatio="none" xlink:href="data:image/png;base64,AAAA"/>"#,
                r#"<image x="20" y="0" width="10" height="10" preserveAspectRatio="none" xlink:href="data:image/png;base64,BBBB"/>"#,
            ],
            "each image element writes the base64 of its own object, in paint order"
        );
    }

    #[test]
    fn the_root_declares_xlink_only_when_an_image_is_drawn() {
        const ROOT_WITHOUT_XLINK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" version="1.1" width="100pt" height="100pt" viewBox="0 0 100 100">"#;
        const ROOT_WITH_XLINK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" version="1.1" width="100pt" height="100pt" viewBox="0 0 100 100">"#;

        let graphic = ObjectLayout::Graphic {
            id: "g1".to_owned(),
            width: 1.0,
            marks: vec![straight_line()],
            style: None,
        };
        let without_image = drawing(Vec::new(), vec![graphic]);
        assert_eq!(
            without_image.lines().nth(1),
            Some(ROOT_WITHOUT_XLINK),
            "a drawing with no image declares no xlink namespace"
        );

        let (scene_object, layout_object) = image_pair();
        let with_image = drawing(vec![scene_object], vec![layout_object]);
        let parsed = roxmltree::Document::parse(&with_image).unwrap_or_else(|error| {
            panic!("a drawing with an image is not well-formed XML: {error}\n{with_image}")
        });
        let image = parsed
            .descendants()
            .find(|node| node.tag_name().name() == "image")
            .expect("the drawing holds one image element");
        assert_eq!(
            image.attribute(("http://www.w3.org/1999/xlink", "href")),
            Some("data:image/png;base64,iVBORw0KGgoA+/8="),
            "xlink:href is in the XLink namespace, which the root declares"
        );
        assert_eq!(
            with_image.lines().nth(1),
            Some(ROOT_WITH_XLINK),
            "a drawing with an image declares the xlink namespace on its root"
        );
    }

    #[test]
    fn a_graphic_width_uses_the_rounded_effective_width() {
        for (width, written) in [(1.234, "1.23"), (1.236, "1.24"), (2.0, "2")] {
            let graphic = ObjectLayout::Graphic {
                id: "g1".to_owned(),
                width,
                marks: vec![straight_line()],
                style: None,
            };
            let content = drawing(Vec::new(), vec![graphic]);
            let group = content
                .lines()
                .find(|line| line.starts_with("<g "))
                .expect("a graphic is drawn in a group");
            let expected = format!(
                r##"<g fill="none" stroke="#000000" stroke-width="{written}" stroke-linecap="round" stroke-linejoin="round">"##
            );
            assert_eq!(
                group, expected,
                "a stroke width of {width} pt is written as {written}, rounded to the hundredth"
            );
        }
    }
}
