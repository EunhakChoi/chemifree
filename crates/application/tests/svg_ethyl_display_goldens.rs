//! The collapsed Et display goldens (T3 R3b). `svg_render.rs` compares each drawing with its golden
//! byte for byte, and a blessing run writes whatever the renderer draws, so a drawing change passes
//! once it is blessed. The tests here state what the three Et goldens must show, so a re-bless that
//! changes one of those facts fails. They read the committed goldens and draw nothing.

use std::error::Error;
use std::fs;
use std::path::Path;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const ETHYL_DISPLAY: &str = "ethyl-display";
const ETHYL_DISPLAY_SERIF: &str = "ethyl-display-serif";
const ETHYL_DISPLAY_MIXED: &str = "ethyl-display-mixed";

/// The hidden terminal a4 of `ethyl-display`. No drawn bond may end there.
const HIDDEN_TERMINAL: (f64, f64) = (78.0, -15.0);
/// The bond lines of `ethyl-display`: b1, from the oxygen to the bare carbon a2, and b2, the
/// boundary bond trimmed at the Et box. The internal bond b3 is not drawn.
const ETHYL_DISPLAY_BONDS: usize = 2;
/// The bond lines of `ethyl-display-mixed`: b1, trimmed at the drawn Et box, then b3 to b7 of the
/// two displays that are not drawn. The hidden bond b2 is not drawn.
const MIXED_BONDS: usize = 6;

/// The committed text of a golden, read from this crate's fixture directory.
fn golden(name: &str) -> TestResult<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/svg")
        .join(format!("{name}.svg"));
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(text)
}

/// The attribute text of the start tag of `element` whose `<` is at `index`: from the space after
/// the name up to the closing `>`. The leading space lets `attribute` match the first attribute.
fn tag_at<'a>(svg: &'a str, index: usize, element: &str) -> Option<&'a str> {
    let space = index + element.len() + 1;
    svg.get(space..)?.split_once('>').map(|(tag, _)| tag)
}

/// Every start tag of `element` in `svg`, in document order.
fn start_tags<'a>(svg: &'a str, element: &str) -> Vec<&'a str> {
    let opening = format!("<{element} ");
    svg.match_indices(opening.as_str())
        .filter_map(|(index, _)| tag_at(svg, index, element))
        .collect()
}

/// The start tag of `element` that opens last before `position`.
fn last_tag_before<'a>(svg: &'a str, element: &str, position: usize) -> Option<&'a str> {
    let opening = format!("<{element} ");
    let index = svg.get(..position)?.rfind(opening.as_str())?;
    tag_at(svg, index, element)
}

/// The value of attribute `name` in `tag`, or `None` when the tag does not set it.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!(" {name}=\"");
    let (_, rest) = tag.split_once(marker.as_str())?;
    rest.split_once('"').map(|(value, _)| value)
}

/// The point at the `x_name` and `y_name` attributes of a bond line.
fn point(tag: &str, x_name: &str, y_name: &str) -> TestResult<(f64, f64)> {
    let x: f64 = attribute(tag, x_name)
        .ok_or_else(|| format!("<line{tag} has no {x_name}"))?
        .parse()?;
    let y: f64 = attribute(tag, y_name)
        .ok_or_else(|| format!("<line{tag} has no {y_name}"))?
        .parse()?;
    Ok((x, y))
}

fn same_point(left: (f64, f64), right: (f64, f64)) -> bool {
    (left.0 - right.0).abs() < 1e-9 && (left.1 - right.1).abs() < 1e-9
}

/// Each label named here is drawn exactly once in its golden.
#[test]
fn ethyl_goldens_draw_each_label_once() -> TestResult {
    let rows: [(&str, &str, usize); 4] = [
        (ETHYL_DISPLAY, "Et", 1),
        (ETHYL_DISPLAY, "O", 1),
        (ETHYL_DISPLAY_SERIF, "Et", 1),
        (ETHYL_DISPLAY_MIXED, "Et", 1),
    ];
    for (name, label, expected) in rows {
        let svg = golden(name)?;
        let needle = format!(">{label}</tspan>");
        let found = svg.matches(needle.as_str()).count();
        assert_eq!(
            found, expected,
            "{name} must draw the label {label} {expected} time(s), found {found}"
        );
    }
    Ok(())
}

/// The collapsed display draws b1 and the trimmed boundary bond b2, and no other bond line.
#[test]
fn ethyl_display_draws_exactly_two_bonds() -> TestResult {
    let svg = golden(ETHYL_DISPLAY)?;
    let lines = start_tags(&svg, "line");
    assert_eq!(
        lines.len(),
        ETHYL_DISPLAY_BONDS,
        "b1 and the trimmed b2 are drawn and the internal b3 is not; found {} bond lines",
        lines.len()
    );
    Ok(())
}

/// No drawn bond end lies at the hidden terminal, and the golden has bond lines to check.
#[test]
fn no_bond_of_ethyl_display_reaches_the_hidden_terminal() -> TestResult {
    let svg = golden(ETHYL_DISPLAY)?;
    let lines = start_tags(&svg, "line");
    assert!(
        !lines.is_empty(),
        "the golden has no bond line, so nothing was checked"
    );
    for tag in lines {
        for (x_name, y_name) in [("x1", "y1"), ("x2", "y2")] {
            let end = point(tag, x_name, y_name)?;
            assert!(
                !same_point(end, HIDDEN_TERMINAL),
                "a bond ends at the hidden terminal {HIDDEN_TERMINAL:?}: <line{tag}"
            );
        }
    }
    Ok(())
}

/// The view box stops before the x position of the hidden terminal.
#[test]
fn ethyl_display_view_box_stops_before_the_hidden_terminal() -> TestResult {
    let svg = golden(ETHYL_DISPLAY)?;
    let root = start_tags(&svg, "svg")
        .into_iter()
        .next()
        .ok_or("the golden has no svg root tag")?;
    let view_box = attribute(root, "viewBox").ok_or("the svg root has no viewBox")?;
    let values = view_box
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<f64>, _>>()?;
    let (min_x, width) = match values.as_slice() {
        [min_x, _, width, _] => (*min_x, *width),
        _ => return Err(format!("the viewBox {view_box} must have four numbers").into()),
    };
    let right = min_x + width;
    assert!(
        right < HIDDEN_TERMINAL.0,
        "the view box must stop before x {}, the hidden terminal; its right edge is {right}",
        HIDDEN_TERMINAL.0
    );
    Ok(())
}

/// The Et label of the serif golden is drawn at 18 pt in the serif face. The face is set on the
/// label group that holds the text, as `settings-wide-serif.svg` does, and the size on the tspan.
#[test]
fn ethyl_display_serif_draws_the_label_in_serif_at_18_point() -> TestResult {
    let svg = golden(ETHYL_DISPLAY_SERIF)?;
    let position = svg
        .find(">Et</tspan>")
        .ok_or("the serif golden draws no Et label")?;
    let tspan = last_tag_before(&svg, "tspan", position).ok_or("no tspan opens the Et label")?;
    let group = last_tag_before(&svg, "g", position).ok_or("no group encloses the Et label")?;
    assert_eq!(
        attribute(tspan, "font-size"),
        Some("18"),
        "the Et label must be 18 pt; its tspan is <tspan{tspan}"
    );
    assert_eq!(
        attribute(group, "font-family"),
        Some("serif"),
        "the Et label must be in the serif face; its group is <g{group}"
    );
    Ok(())
}

/// The custom label and the fragment label of the two displays that are not drawn do not appear.
#[test]
fn ethyl_display_mixed_draws_no_custom_or_fragment_label() -> TestResult {
    let svg = golden(ETHYL_DISPLAY_MIXED)?;
    for label in ["Ethyl", "iPr"] {
        assert!(
            !svg.contains(label),
            "{label} is the label of a display that is not drawn; it must not appear as text"
        );
    }
    Ok(())
}

/// The two displays that are not drawn keep their full graph, so their bonds are drawn.
#[test]
fn ethyl_display_mixed_keeps_the_full_graph_of_the_undrawn_displays() -> TestResult {
    let svg = golden(ETHYL_DISPLAY_MIXED)?;
    let lines = start_tags(&svg, "line");
    assert_eq!(
        lines.len(),
        MIXED_BONDS,
        "b1 is drawn trimmed, b3 to b7 are drawn, and the hidden b2 is not; found {} bond lines",
        lines.len()
    );
    Ok(())
}
