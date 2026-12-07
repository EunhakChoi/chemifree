# P38 completion: common scene renderer and SVG export (bounded)

Roadmap scope: "화학 결합·문자 shaping·bounds·transform·clip·레이어를 공통 renderer에서 생성하고 웹 표시와 SVG 출력에 연결한다." Acceptance: "고정 폰트·locale에서 glyph·bounds·Unicode·선폭·겹침·다중 장면을 대조하고 파일 생성과 시각 정확성을 따로 판정한다."

Closed with documented limits on 2026-12-08, within the scope documented in docs/CONTRACT.md ("SVG drawing export (P38a)" and the `render.scene` row) and docs/ARCHITECTURE.md ("Rendering").

Delivered by:
- #225 (P38a1 renderer core)
- #226 (P38a2 bounded SVG export)
- #232 (P38b1 scene graphics and images)
- #244 (P38b2 captions)
- #247 (web SVG panel)
- track T3:
  - #305 R1 `render.scene`
  - #306 R2: the web paints graphics and images from `render.scene`
  - #307 R3a radical dots and attachment marks
  - #308 R3b plain Et display
  - #309 R4a image orientation model and drawing
  - #310 R4b image quarter-turn rotation and reflection, native v31

The last code delivery is #310, merge commit `64d3749e`; main CI run 47864516406 succeeded on it. Slice records: `p38a1-svg-renderer.md`, `p38a-svg-export.md`, `p38b1-svg-scene-objects.md` and `p38b2-svg-captions.md`. The T3 slices are recorded in docs/HANDOFF.ko.md and in each PR's review comment.

## How the scope is read

- **"공통 renderer"** (common renderer) is read as the T3 plan in docs/ARCHITECTURE.md.
  - The Rust layout (`DrawingLayout`, returned as data by `render.scene`) is the single source for scene graphics and images, which the SVG export and the web canvas both draw.
  - Text-bearing atom, bond and label geometry stays in TypeScript until a font engine exists. It is tied to the Rust port by the parity fixture (19 golden documents).
  - The user approved this order on 2026-12-07. The planning basis dates from the 2026-11-10 architecture review.
- **"transform"** is met by:
  - the scene's own transforms (selection rotation and reflection, P32/P36f);
  - image orientation: quarter turns and reflections, drawn by the SVG export, `render.scene` and the canvas.
  
  User decision (2026-12-07): images turn only by quarter turns and reflect, following the rectangle/ellipse precedent.
- **"clip·레이어"** (clip, layers) moved to P36. Both independent advisors agreed: P36's acceptance already lists them, no later row depends on them, and the document model has neither, so building them here would have meant inventing their semantics.
- **"고정 폰트·locale에서 glyph … Unicode 대조"** (glyph and Unicode comparison under a fixed font and locale) needs a font engine with shaping and glyph outlines (P38b3). This was not scheduled, and the row closes without it. Milestone M1 already judged this row by the bounded SVG export.

## Criterion → evidence

| Criterion | Evidence |
|---|---|
| Line width, overlap, bounds of the drawn model | `crates/application/tests/svg_render.rs`: byte-exact goldens, structure checks, a tight view box, determinism. The parity fixture `parity.json` and `scripts/svg-parity-client-check.mjs` compare the Rust layout with the web geometry: bonds, labels, marks, the Et display, graphics, images, captions. |
| Multiple scenes | Multi-placement documents in the goldens; scene order of instances, graphics, images and captions (P38b1, `scene-order` checks). |
| File generation judged separately from visual accuracy | Export: `document.export` with `svg`, with losses, consent, the digest and refusal of SVG import (`svg_operations.rs`, `svg_loss_drift.rs`, conformance `svg-export-*`). The drawn model: goldens, parity and the web browser checks of the painted canvas (`test:browser:*` graphic and image steps). |
| Common renderer connected to web display and SVG output | `render.scene` (`render_scene.rs`, conformance `render-scene-layout`); the web paints graphics and images from it (`web-scene-layout-client-check.mjs`, `web-render-scene-client-check.mjs`, browser steps). |
| Transforms | Image orientation for all eight orientations × every transform, checked against the drawing matrix (R4a/R4b tests). Native v31 round trip (`image_orientation_format.rs`). |

## Documented limits (not done)

- **Font engine (P38b3), not scheduled.** Text shaping, text bounds, embedded fonts and glyph outlines are not done, and neither is the glyph and Unicode comparison under a fixed font and locale. Text is drawn with generic font families and measured from a bundled advance table. No open roadmap row owns this work; it needs P38 reopened or a new row.
- **Shared renderer for text.** Atom, bond and label geometry is still implemented twice, in TypeScript and in the Rust port. The parity fixture ties the two.
- **Displays that need measured text.** Et displays with a custom label, fragment displays and displays under a label style stay the `abbreviation_display` consent loss until a font engine exists (user decision, 2026-12-07). So does label typography (`label_typography`).
- **Clip and layers** moved to P36.
- **Image rotation** at angles other than quarter turns, and diagonal reflection, are refused (`image_unsupported`).
- **General vector output** beyond the bounded SVG export is not done, and no open row owns it. PNG export is P39. Pages and PDF are P40.
