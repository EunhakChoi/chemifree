# P40 completion: pages, page layout, PDF and print (bounded)

Roadmap scope: "페이지 크기·방향·여백·배치와 페이지 이동·복제, 인쇄/PDF 출력을 제공한다." Acceptance: "화면·내보내기·인쇄의 페이지 범위와 단위가 일치하고 페이지 경계의 텍스트·이미지·구조가 잘리거나 사라지지 않는다."

Closed with documented limits on 2026-12-09, within the scope documented in docs/CONTRACT.md "Page setup (P40)", "Page operations (P40 S2)", "PDF drawing export (P40 S4a)" and "Export region (P40 S5)". It was delivered by six PRs:
- #315 (S1): the optional `page_setup` model, the `set_page_setup` command, native v32 and the `page_setup` loss.
- #316 (S2): page units and cells in `render.scene` (`chemifree-scene-5`), `document.page_move(_plan)` and `document.page_duplicate(_plan)`.
- #317 (S3): the web Page setup card, the page grid on the canvas and its status line.
- #318 (S4a): `document.export` format `pdf` (krilla and krilla-svg with the bundled fonts) over HTTP, CLI and MCP.
- #319 (S4b): the web PDF document export and Print (PDF).
- #320 (S5): the export region (whole drawing, page cell, selection) for SVG, PNG and PDF, and the web Region select.

The last code delivery is #320, merge commit `4a713534`. Main CI run 48114699006 succeeded on it.

## Decisions

User decisions (2026-12-08). Where the two independent advisors disagreed, the user chose:
- A page is a grid of equal cells laid over the one canvas. Pages do not own objects, and the document keeps one graph.
- A new setup starts at A4 portrait with 36 pt margins, and the web's first grid is one cell. The Page setup card sits on the right.
- PDF is written from the SVG export with krilla 0.8.2 and krilla-svg 0.8.1 (resvg 0.47 trees coexist with the PNG's resvg 0.50), so there is no second painter. Print is the PDF download; there is no operating-system printing.
- A page unit is an instance's connected component or an outermost scene object. Membership is by laid-out ink, and a unit belongs to the cell it overlaps most. Units that cross a page edge are refused by move and duplicate.
- Exports take a region (whole drawing, page, selection), which closes the crop left over from P39. A selection covers the ink of the whole units it touches; page crossing is measured against the printable rectangle; Print follows the Export card's region.

The advisors agreed on the rest, and the lead went ahead.

## How the scope is read

| Scope item | Reading |
|---|---|
| "페이지 크기·방향" (page size, orientation) | `size_pt` 72 to 14,400 pt, presets A4 and Letter or custom; orientation is derived from width and height. |
| "여백" (margins) | `margins_pt` on four sides; a printable area must remain. |
| "배치" (layout) | `origin_pt` plus `columns` × `rows` (1 to 64 each, at most 256 cells) over the canvas. |
| "페이지 이동·복제" (move, duplicate pages) | `document.page_move` swaps the contents of two cells; `document.page_duplicate` copies a cell's units into an empty cell (chemistry as new atoms in the same graph). Each has a read-only plan and is one undoable edit. |
| "인쇄/PDF 출력" (print, PDF output) | `document.export` format `pdf`: one page per cell, including empty cells, clipped to the cell; without a setup, one page of the view box. Print (PDF) in the web downloads the same file. |

## Criterion → evidence

| Criterion | Evidence |
|---|---|
| Screen, export and print use the same page range | One computation in `crates/application/src/svg/pages.rs` gives the cells, units and membership to `render.scene` `pages` (the web grid and page list), the page operations, the PDF pages and the page region. PDF page N is the web's Page N (row-major, from 0 on the wire, from 1 in labels). Tests: `page_scene_units.rs`, `pdf_export.rs`, `export_region.rs`, `web-page-scene-client-check.mjs`, `web-pages-check.mjs`. |
| Screen, export and print use the same units | All page geometry is in pt on the wire and in the file (`size_pt`, `rect_pt`, `printable_rect_pt`, PDF `width_pt`/`height_pt`); the web converts only for display in the chosen unit (`web-page-setup-client-check.mjs`, `web-pdf-export-client-check.mjs`). |
| Text, images and structures at a page edge are not cut or lost silently | A unit is never split: move and duplicate refuse a crossing unit (`page_move.rs`, `page_duplicate.rs`). An export that would cut a unit reports a consent-required loss before writing (`pdf_page_crossing`, `pdf_off_grid`, `region_crossing`), so nothing is cut without the user accepting it (`pdf_export.rs`, `export_region.rs`, conformance `pdf-export-pages`, `pdf-export-refused`, `export-region`). Text is embedded with the bundled faces and images from their data (`pdf_writer.rs`). |

## Documented limits (not done)

- Pages are a grid over one canvas, not separate page objects. There is no per-page setup, mixed sizes or orientations, page order other than the grid, headers, footers or page numbers.
- A unit that crosses an edge is reported and, with consent, clipped; nothing reflows or splits a structure across pages.
- Print is a PDF download; there is no print dialog, printer selection or operating-system print path.
- Each PDF page draws the whole drawing under its clip, so the file grows with the number of cells. The only bound is the 8 MiB reply, with no time limit or cancel.
- The PDF is untagged and has no outline; text uses only the bundled faces.
- Raster font losses of a region export are computed over the whole drawing's text, so a region may ask consent for a glyph it does not show.
- MOL, SDF, SMILES, CDXML and CDX take no region.
