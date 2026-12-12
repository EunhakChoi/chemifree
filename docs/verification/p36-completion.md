# P36 completion: graphics, images and layers (bounded)

Roadmap scope: "벡터 객체·반응/전자 화살표·이미지의 생성·변환·순서·스타일을 지원하고 분자와 별도 장면 객체로 다룬다. Orbital·전하/전자 기호 등 명세의 과학 그래픽도 장면 타입별로 지원한다." Acceptance: "회전·clip·그룹·레이어와 이미지 수명·저장·Undo를 검사하고 화살표 위치를 반응 역할로 자동 단정하지 않는다."

Closed with documented limits on 2026-12-12, within the scope documented in docs/CONTRACT.md "Arrow appearance (P36 S1a)", "Graphic style (P36 S2a)", "Scientific symbols (P36 S3a)", "Orbitals (P36 S4a)", "Image crop (P36 S5a)", "Scene order labels and image lifecycle (P36 S6)" and the earlier P36a-k sections. It was delivered by the earlier slices and by the T3 close slices.

Earlier slices (P36a to P36k, 2026-11; per-slice records are docs/verification/p36a-*.md to p36k-*.md, and the PR and main CI table is in docs/HANDOFF.ko.md "P36 현재 기준"):
- #204 (P36a): `update_graphic_points` on an existing line, arrow or rectangle.
- #206 (P36b): canvas endpoint drag handles for one graphic.
- #207 (P36c): the Graphic tool (line, arrow, rectangle); its main CI failed in the browser job and #209 followed.
- #208 (P36d): per-graphic `line_width_pt`.
- #210 (P36e): styled graphics in the scene clipboard.
- #211 (P36f): arbitrary-angle input beside the fixed rotations.
- #212 (P36g): First/Last scene order buttons (renamed in S6).
- #213 (P36h): axis-aligned ellipse.
- #214 (P36i): closed polygon of 3 to 64 vertices.
- #215 (P36j): single open cubic spline.
- #216 (P36k): embedded static PNG images; its main CI failed in a browser test, #217 fixed it, and #219 fixed an image covering a molecule label shadow.

T3 close slices (2026-12-09 to 2026-12-10):
- #322 (S1a): arrow heads (`none`, `full`, `half_left`, `half_right`, `open`) and straight-arrow variants (`single`, `equilibrium`, `retrosynthetic`, `resonance`), `set_graphic_arrow`, native v33.
- #323 (S1b): the web Arrow appearance form.
- #324 (S2a): `set_graphic_style` (colour, dash, fill), native v34.
- #325 (S2b): the web Graphic style form.
- #326 (S3a): scientific symbols (plus, minus, circled plus, circled minus, radical, lone pair, dagger), native v35.
- #327 (S3b): the web Symbol tool and form.
- #328 (S4a): orbitals (s, oval, lobe, p, hybrid, dz2, dxy), native v36.
- #329 (S4b): the web Orbital tool and form.
- #331 (S5a): `set_image_crop`, native v37.
- #332 (S5b): the web Crop form.
- #333 (S6): ChemDraw scene order names and the image lifecycle tests.

#330 (a CI timeout change) is not a P36 slice. The last code delivery is #333, merge commit `bf13de03`. Main CI run 48968436951 succeeded on it.

This record's own change adds one test, `a_save_as_copy_holds_the_oriented_cropped_image_in_its_place` in `crates/application/tests/image_lifecycle.rs`, which closes the gap that no test asserted that an image survives Save as copy.

## Decisions

User and advisor decisions for the T3 close (2026-12-09 and 2026-12-10). Where the two independent advisors disagreed, the user chose:
- Clip is the image crop only, with no object or group clip.
- Layers are the existing z-order inside one parent, with Forward and Backward steps; there are no named, locked or hidden layers.
- An arrow has no reaction role. Its position never decides a role, and nothing in `chem.*`, layout, reactions or the codecs reads it.
- Style is colour, dash and fill; the dash lengths scale with the line width (user choice).
- Symbols and orbitals follow the reference analysis only as a description of behaviour, with independently designed geometry. Symbol stroke widths are fixed and a symbol's kind cannot change (user choice). An orbital has one size, the lobe length, and its centre point is used for selection and arrangement (user choice).
- Image crop is Chemifree policy because the reference analysis has no cropping behaviour. The service computes the cropped box, and an SVG or PDF export reports the hidden pixels without asking consent (user choice).
- The four order buttons carry the ChemDraw names (Send Backward, Bring Forward, Send to Back, Bring to Front), with no keyboard shortcuts, and draft recovery is part of the lifecycle checks (user choice).

The advisors agreed on the rest, and the lead went ahead.

## How the scope is read

| Scope item | Reading |
|---|---|
| Vector objects, creation | Line, rectangle, ellipse, polygon (3 to 64 vertices), open cubic spline, arrow, created by the Graphic tool or by command (P36a-j). |
| Reaction and electron arrows | Arrows with head and variant appearance, and a spline with heads for a curved electron arrow. Appearance only; no role, and no binding to atoms or bonds. |
| Images | Embedded static PNG images (P36k) with quarter-turn orientation and reflection (T3 R4) and an integer-pixel crop (S5a). |
| Transform | The scene transform rotates and reflects scene objects; images only by quarter turns and horizontal or vertical reflection; arbitrary angles are refused for rectangles, ellipses and images. |
| Order and layers | `reorder` within a parent, groups, ungroup, with the four ChemDraw-named buttons. |
| Style | Per-graphic line width, colour, dash and fill, and caption colours elsewhere. |
| Scientific graphics | Seven symbols and nine orbital kinds as scene objects with no chemical meaning. |
| "이미지 수명·저장·Undo" | One image through orient, crop, group, reorder, ungroup, undo and redo, save and reopen, export, draft recovery, delete and its Undo, and Save as copy. |

## Criterion → evidence

| Criterion | Evidence |
|---|---|
| Rotation is checked | `selection_transform.rs` (rectangle refusal `transform_rectangle_unsupported`), `ellipse.rs` (`transform_ellipse_unsupported`) and `image_transform_plan.rs` (image transform plans and the `image_unsupported` refusal), `svg_image_orientation.rs` (drawn orientations), the lifecycle chain in `image_lifecycle.rs` (mirror then quarter turn, box and orientation asserted), `web-selection-rotation-client-check.mjs`, `web-image-orientation-client-check.mjs` and the browser check `web-selection-rotation-check.mjs`. |
| Clip is checked | `image_crop.rs` (the command, the box rule, refusals, history), `crates/providers/tests/image_crop_format.rs` (native v37), `assert_cropped_svg` in `image_lifecycle.rs` (one nested svg with the crop view box and the stored PNG unchanged), the hidden-pixel notice from SVG and PDF only, `web-image-crop-client-check.mjs` (web drawing against the SVG golden) and the browser check `web-image-crop-check.mjs`. |
| Groups are checked | `scene.rs` (grouping, replay and history across reopening), the group, reorder inside a group and ungroup steps of `image_lifecycle.rs`, and the browser checks `web-scene-order-check.mjs` and `web-selection-rotation-check.mjs`. |
| Layers (order) are checked | The `reorder` steps at group and root level in `image_lifecycle.rs`, `web-scene-order-client-check.mjs` and the browser check `web-scene-order-check.mjs` with the four button names. |
| Image lifecycle: save | The lifecycle test saves, reads the file at format version 37 and reopens it with the same state; `a_save_as_copy_holds_the_oriented_cropped_image_in_its_place` checks that Save as copy keeps the bytes, crop, orientation, box and root order in the copy and again after the copy is reopened. |
| Image lifecycle: Undo | The lifecycle test undoes every step to the start and redoes every step, each against the recorded state; `undoing_a_delete_after_a_reorder_restores_the_image_at_its_index` covers delete and its Undo and redo. The browser check `web-image-check.mjs` workspace stage does Crop, Bring Forward and Send Backward, Undo and Redo, then saves, reloads and checks the crop and order. |
| Image lifecycle: recovery | `a_recovered_draft_restores_the_oriented_cropped_image_in_its_place` (autosave, simulated crash, recover, undo of the last reorder). |
| Image lifecycle: export | SVG, PDF and PNG export after the reopen in the lifecycle test; `svg_image_orientation.rs` for the drawn image. |
| An arrow position is not taken as a reaction role | The arrow has no role field (CONTRACT "Arrow appearance"); `graphic_arrow.rs` covers the arrow field and its edits and has no role to check; CDXML and CDX report graphics as the `scene_object` loss (`image.rs`). |

The checks run by CI are the commands in the repository's CI workflow, including `test:client` and the `test:browser:*` steps named above; the executions are recorded by the CI of each slice's PR and the main CI runs in docs/HANDOFF.ko.md.

## Documented limits (not done)

- No object or group clip; the only clip is the image crop (integer pixels of the stored PNG).
- No named, locked or hidden layers; the layer is the z-order inside one parent.
- No keyboard shortcuts for scene order.
- No multi-object or cross-parent reorder; the four buttons move one selected object within its parent.
- No dipole or no-go arrows; arrows carry no reaction role and no binding to atoms or bonds.
- No query symbols, no bio shapes, no arcs, no multi-segment or closed curves, no gradients or hatches.
- A symbol's kind is fixed; symbols and orbitals have no chemical meaning (a plus beside an atom changes no charge) and are lost in CDXML, CDX, MOL, SDF and SMILES exports as `scene_object`.
- There is no image clipboard; only PNG is accepted (URLs, JPEG, GIF and SVG are refused); replacing an image is delete then add; there is no OCR or image-to-graph conversion.
- Images turn only by quarter turns and mirror horizontally or vertically; there are no interactive resize handles.
- An SVG or PDF export of a cropped image embeds the whole original PNG, including the cropped-away pixels; this is reported, not consented.
- Arbitrary-angle rotation of rectangles, ellipses and images is refused; there is no custom pivot or rotation gesture.
- A caption-shadow ink-fit browser check failed once and passed on rerun; its cause is not determined (issue #220).
