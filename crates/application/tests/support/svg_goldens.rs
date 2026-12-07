//! The golden documents of the SVG renderer as transaction commands, shared by `svg_render.rs`
//! (goldens and the parity fixture) and `render_scene.rs` (the scene layout of each parity
//! document).
#![allow(dead_code, reason = "each test target uses a different subset")]

use serde_json::{Value, json};

/// A 1x1 RGBA PNG as base64 text: the image the other image tests send.
pub const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DQAAAEgQGALFXOsAAAAABJRU5ErkJggg==";

// Commands name atoms by id and bonds by id, as the existing transaction tests do. Atoms are `a1`,
// `a2`, ... and bonds are `b1`, `b2`, ..., each numbered in the order a command creates it. A
// `bond_to` creates one bond, and so does an `add_bond`.

/// A carbon chain ending in an oxygen: bare vertices, with one labelled atom.
pub fn chain_commands() -> Value {
    json!([
        {"op":"add_atom","element":"C","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":-15},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"O","position":{"x":52,"y":0},"bond_to":{"atom":"a2","order":"single"}}
    ])
}

/// Every bond order: a double (marked crossed, so drawn as two crossing lines), a triple, a
/// benzene ring of aromatic bonds, a dative bond from a labelled nitrogen, a list-query bond and
/// an unknown bond.
pub fn bond_order_commands() -> Value {
    json!([
        {"op":"add_atom","element":"C","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":0},"bond_to":{"atom":"a1","order":"double"}},
        {"op":"add_atom","element":"C","position":{"x":0,"y":40}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":40},"bond_to":{"atom":"a3","order":"triple"}},
        {"op":"add_atom","element":"C","position":{"x":20,"y":130}},
        {"op":"add_atom","element":"C","position":{"x":10,"y":147.32},"bond_to":{"atom":"a5","order":"aromatic"}},
        {"op":"add_atom","element":"C","position":{"x":-10,"y":147.32},"bond_to":{"atom":"a6","order":"aromatic"}},
        {"op":"add_atom","element":"C","position":{"x":-20,"y":130},"bond_to":{"atom":"a7","order":"aromatic"}},
        {"op":"add_atom","element":"C","position":{"x":-10,"y":112.68},"bond_to":{"atom":"a8","order":"aromatic"}},
        {"op":"add_atom","element":"C","position":{"x":10,"y":112.68},"bond_to":{"atom":"a9","order":"aromatic"}},
        {"op":"add_bond","begin":"a10","end":"a5","order":"aromatic"},
        {"op":"add_atom","element":"N","position":{"x":60,"y":0}},
        {"op":"add_atom","element":"C","position":{"x":80,"y":-20}},
        {"op":"add_bond","begin":"a11","end":"a12","order":"dative"},
        {"op":"add_atom","element":"C","position":{"x":-40,"y":0}},
        {"op":"add_atom","element":"C","position":{"x":-66,"y":0}},
        {"op":"add_bond","begin":"a13","end":"a14","order":"query","query":{"kind":"list","orders":["single","double"]}},
        {"op":"add_atom","element":"C","position":{"x":-40,"y":40}},
        {"op":"add_atom","element":"C","position":{"x":-66,"y":40}},
        {"op":"add_bond","begin":"a15","end":"a16","order":"unknown"},
        {"op":"set_bond_mark","bond":"b1","mark":{"kind":"crossed"}}
    ])
}

/// A wedge narrow at its begin, a hash narrow at its end, a wavy bond, and a wedge that ends at a
/// labelled nitrogen and is cut short there.
pub fn stereo_mark_commands() -> Value {
    json!([
        {"op":"add_atom","element":"C","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":0},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":0,"y":40}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":40},"bond_to":{"atom":"a3","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":0,"y":80}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":80},"bond_to":{"atom":"a5","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":0,"y":120}},
        {"op":"add_atom","element":"N","position":{"x":26,"y":120},"bond_to":{"atom":"a7","order":"single"}},
        {"op":"set_bond_mark","bond":"b1","mark":{"kind":"wedge","narrow":"begin"}},
        {"op":"set_bond_mark","bond":"b2","mark":{"kind":"hash","narrow":"end"}},
        {"op":"set_bond_mark","bond":"b3","mark":{"kind":"wavy"}},
        {"op":"set_bond_mark","bond":"b4","mark":{"kind":"wedge","narrow":"begin"}}
    ])
}

/// Label content: stated hydrogens on a carbon whose bond leans right (so they are drawn left), a
/// nitrogen with three stated hydrogens and a +1 charge, a 13C isotope, an O with a 2- charge, a
/// carbon with unknown hydrogens, two atom queries (one with four elements, which is truncated,
/// and one negated), and every carbon labelled.
pub fn label_commands() -> Value {
    json!([
        {"op":"add_atom","element":"N","position":{"x":0,"y":0},"hydrogens":{"mode":"specified","count":3}},
        {"op":"update_atom","atom":"a1","charge":1},
        {"op":"add_atom","element":"C","position":{"x":30,"y":0},"hydrogens":{"mode":"specified","count":3}},
        {"op":"add_atom","element":"C","position":{"x":60,"y":0},"bond_to":{"atom":"a2","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":0,"y":40}},
        {"op":"update_atom","atom":"a4","isotope":13},
        {"op":"add_atom","element":"O","position":{"x":0,"y":80}},
        {"op":"update_atom","atom":"a5","charge":-2},
        {"op":"add_atom","element":"C","position":{"x":30,"y":80}},
        {"op":"update_atom","atom":"a6","hydrogens":{"mode":"unknown"}},
        {"op":"add_atom","query":{"kind":"list","elements":["N","O","S","P"]},"position":{"x":0,"y":120}},
        {"op":"add_atom","query":{"kind":"list","elements":["N","O"],"negated":true},"position":{"x":30,"y":120}},
        {"op":"update_settings","carbon_labels":"all"}
    ])
}

/// A carbonyl with a 2.4 pt line width, a serif face and an 18 pt label.
pub fn serif_commands() -> Value {
    json!([
        {"op":"add_atom","element":"C","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"O","position":{"x":26,"y":0},"bond_to":{"atom":"a1","order":"double"}},
        {"op":"update_settings","line_width_pt":2.4,"label_font":"serif","label_size_pt":18}
    ])
}

/// Labelled atoms and an aromatic bond in a monospace face at 6 pt.
pub fn monospace_commands() -> Value {
    json!([
        {"op":"add_atom","element":"N","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"O","position":{"x":26,"y":0},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":0,"y":40}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":40},"bond_to":{"atom":"a3","order":"aromatic"}},
        {"op":"update_settings","label_font":"monospace","label_size_pt":6}
    ])
}

/// A two-atom molecule and a second instance of it, offset from the first.
pub fn two_instance_commands() -> Value {
    json!([
        {"op":"add_atom","element":"C","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"O","position":{"x":26,"y":0},"bond_to":{"atom":"a1","order":"double"}},
        {"op":"add_instance","offset":{"x":80,"y":40}}
    ])
}

/// Two instances with one graphic of each shape between them: a line, a rectangle, an ellipse (with
/// an explicit width of 2.75 pt), an arrow, a polygon and a spline. Object ids follow creation
/// order, with `s1` the document's instance, so `s4` is the ellipse. The second instance is added
/// last, so it is drawn last.
pub fn scene_graphics_commands() -> Value {
    json!([
        {"op":"add_atom","element":"C","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"O","position":{"x":26,"y":0},"bond_to":{"atom":"a1","order":"double"}},
        {"op":"add_graphic","shape":"line","points":[{"x":0,"y":30},{"x":30,"y":30}]},
        {"op":"add_graphic","shape":"rectangle","points":[{"x":40,"y":30},{"x":60,"y":45}]},
        {"op":"add_graphic","shape":"ellipse","points":[{"x":70,"y":30},{"x":90,"y":45}]},
        {"op":"set_graphic_line_width","object":"s4","line_width_pt":2.75},
        {"op":"add_graphic","shape":"arrow","points":[{"x":0,"y":60},{"x":30,"y":60}]},
        {"op":"add_polygon","vertices":[{"x":40,"y":55},{"x":60,"y":55},{"x":50,"y":70}]},
        {"op":"add_spline","points":[{"x":70,"y":60},{"x":75,"y":50},{"x":85,"y":70},{"x":90,"y":60}]},
        {"op":"add_instance","offset":{"x":0,"y":110}}
    ])
}

/// A molecule, then a 20 by 10 pt image, then the molecule again below it.
pub fn scene_image_commands() -> Value {
    json!([
        {"op":"add_atom","element":"C","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"O","position":{"x":26,"y":0},"bond_to":{"atom":"a1","order":"double"}},
        {"op":"add_image","mime_type":"image/png","data_base64":PNG,"origin":{"x":0,"y":30},"size_pt":{"x":20,"y":10}},
        {"op":"add_instance","offset":{"x":0,"y":60}}
    ])
}

/// A rectangle, an arrow and an ellipse, and no atom.
pub fn graphics_only_commands() -> Value {
    json!([
        {"op":"add_graphic","shape":"rectangle","points":[{"x":0,"y":0},{"x":40,"y":20}]},
        {"op":"add_graphic","shape":"arrow","points":[{"x":10,"y":40},{"x":50,"y":40}]},
        {"op":"add_graphic","shape":"ellipse","points":[{"x":60,"y":10},{"x":80,"y":30}]}
    ])
}

/// Five captions in a caption-only document: a left caption with a subscript; a centre caption with
/// an italic serif run, a superscript and a bold run whose spaces are kept; a right caption in a
/// monospace face with a subscript; a left caption with a size override, an outline, a stored
/// colour and a shadow on one run, so that the shadow copy hides the other runs; a centre caption
/// of Greek letters and the equilibrium arrow.
pub fn caption_commands() -> Value {
    json!([
        {"op":"add_caption","anchor":{"x":0,"y":20},"alignment":"left","runs":[
            {"text":"H","script":"baseline"},
            {"text":"2","script":"subscript"},
            {"text":"O","script":"baseline"}
        ]},
        {"op":"add_caption","anchor":{"x":60,"y":50},"alignment":"center","runs":[
            {"text":"x","script":"baseline","style":"italic","font":"serif"},
            {"text":"2","script":"superscript"},
            {"text":" + ","script":"baseline","weight":"bold"},
            {"text":"1","script":"baseline"}
        ]},
        {"op":"add_caption","anchor":{"x":120,"y":80},"alignment":"right","runs":[
            {"text":"CH","script":"baseline","font":"monospace"},
            {"text":"3","script":"subscript","font":"monospace"},
            {"text":"OH","script":"baseline"}
        ]},
        {"op":"add_caption","anchor":{"x":0,"y":120},"alignment":"left","runs":[
            {"text":"Ω","script":"superscript","size_pt":18},
            {"text":"α","script":"baseline","size_pt":18,"outline":true},
            {"text":"β","script":"baseline","color":"#1A2B3C","shadow":true},
            {"text":"γ","script":"baseline"}
        ]},
        {"op":"add_caption","anchor":{"x":60,"y":160},"alignment":"center","runs":[
            {"text":"Δ","script":"baseline"},
            {"text":" ⇌ ","script":"baseline"},
            {"text":"α","script":"superscript"}
        ]}
    ])
}

/// A carbon of each radical kind (sans-serif, 12 pt): a doublet bonded to an oxygen above it, so
/// the bond is trimmed at the dots, then a singlet, a triplet and an unknown radical.
pub fn radical_commands() -> Value {
    json!([
        {"op":"add_atom","element":"C","position":{"x":0,"y":0},"radical":"doublet"},
        {"op":"add_atom","element":"O","position":{"x":0,"y":-30},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":30,"y":0},"radical":"singlet"},
        {"op":"add_atom","element":"C","position":{"x":60,"y":0},"radical":"triplet"},
        {"op":"add_atom","element":"C","position":{"x":90,"y":0},"radical":"unknown"}
    ])
}

/// Attachment points in a serif face at 18 pt: a nitrogen with three, bonded to a carbon below it,
/// and an oxygen with a triplet radical and two attachment points.
pub fn attachment_point_commands() -> Value {
    json!([
        {"op":"add_atom","element":"N","position":{"x":0,"y":0},"attachment_points":[1,2,3]},
        {"op":"add_atom","element":"C","position":{"x":0,"y":40},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"O","position":{"x":50,"y":0},"radical":"triplet","attachment_points":[1,4]},
        {"op":"update_settings","label_font":"serif","label_size_pt":18}
    ])
}

/// Marks beside hydrogens drawn on the left, in a monospace face at 9 pt: a nitrogen with two
/// stated hydrogens, an unknown radical and attachment point 2, whose bond leans right, and an
/// oxygen with a doublet radical.
pub fn marks_hydrogens_left_commands() -> Value {
    json!([
        {"op":"add_atom","element":"N","position":{"x":0,"y":0},"hydrogens":{"mode":"specified","count":2},"radical":"unknown","attachment_points":[2]},
        {"op":"add_atom","element":"C","position":{"x":26,"y":0},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"O","position":{"x":26,"y":30},"radical":"doublet","bond_to":{"atom":"a2","order":"single"}},
        {"op":"update_settings","label_font":"monospace","label_size_pt":9}
    ])
}

/// An Et display at the default label font and size (T3 R3b): an oxygen a1, a bare carbon a2, and
/// the ethyl a3-a4 collapsed at a3, a carbon that would otherwise be a bare vertex. The boundary
/// bond b2 is trimmed at the Et box; the terminal a4 and the internal bond b3 are not drawn.
pub fn ethyl_display_commands() -> Value {
    json!([
        {"op":"add_atom","element":"O","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":-15},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":52,"y":0},"bond_to":{"atom":"a2","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":78,"y":-15},"bond_to":{"atom":"a3","order":"single"}},
        {"op":"collapse_ethyl","instance":"s1","anchor":"a3","terminal":"a4"}
    ])
}

/// An Et display in a serif face at 18 pt: a nitrogen a1 straight above the anchor a2, so the
/// boundary bond b1 is vertical and trimmed at the top of the Et box, and the terminal a3.
pub fn ethyl_display_serif_commands() -> Value {
    json!([
        {"op":"add_atom","element":"N","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"C","position":{"x":0,"y":30},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":45},"bond_to":{"atom":"a2","order":"single"}},
        {"op":"collapse_ethyl","instance":"s1","anchor":"a2","terminal":"a3"},
        {"op":"update_settings","label_font":"serif","label_size_pt":18}
    ])
}

/// Three displays in one document: an Et display at a2 (terminal a3), which is drawn; an Et display
/// at a5 (terminal a6) relabelled `Ethyl`, and a fragment display `iPr` whose members are a8, a9
/// and a10 (anchor a8). The last two are not drawn: they keep their full graph and the
/// `abbreviation_display` loss.
pub fn ethyl_display_mixed_commands() -> Value {
    json!([
        {"op":"add_atom","element":"O","position":{"x":0,"y":0}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":-15},"bond_to":{"atom":"a1","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":52,"y":0},"bond_to":{"atom":"a2","order":"single"}},
        {"op":"add_atom","element":"O","position":{"x":0,"y":50}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":35},"bond_to":{"atom":"a4","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":52,"y":50},"bond_to":{"atom":"a5","order":"single"}},
        {"op":"add_atom","element":"O","position":{"x":0,"y":100}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":85},"bond_to":{"atom":"a7","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":52,"y":100},"bond_to":{"atom":"a8","order":"single"}},
        {"op":"add_atom","element":"C","position":{"x":26,"y":115},"bond_to":{"atom":"a8","order":"single"}},
        {"op":"collapse_ethyl","instance":"s1","anchor":"a2","terminal":"a3"},
        {"op":"collapse_ethyl","instance":"s1","anchor":"a5","terminal":"a6"},
        {"op":"update_abbreviation_label","instance":"s1","anchor":"a5","text":"Ethyl"},
        {"op":"contract_fragment","instance":"s1","anchor":"a8","members":["a8","a9","a10"],"text":"iPr"}
    ])
}
