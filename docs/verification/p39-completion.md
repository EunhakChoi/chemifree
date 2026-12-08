# P39 completion: PNG and basic image export (bounded)

Roadmap scope: "지정 DPI·crop·배경·alpha로 PNG를 생성하고 클립보드 이미지 복사를 연결한다. 추가 raster 형식은 포맷별 지원 상태로 표시한다." Acceptance: "크기·투명도·font fallback·선명도·빈 문서·큰 이미지 한도를 검사한다. 벡터 결과와 raster 결과의 비교 기준을 구분한다."

Closed with documented limits on 2026-12-08, within the scope documented in docs/CONTRACT.md "PNG drawing export (P39 S1)". It was delivered by two PRs:
- #312 (S1): the service export over HTTP, CLI and MCP.
- #313 (S2): the web Export card PNG picture, Copy PNG image, and the refusal of other raster formats.

The last code delivery is #313, merge commit `2e40af34`. Main CI run 47973929681 succeeded on it.

## Decisions

User decisions (2026-12-08). The two independent advisors disagreed on the first two; the user chose:
- Rasterize the existing SVG export with resvg 0.50 instead of building a second painter.
- Bundle these fonts and never use system fonts:
  - Geist Regular and Medium for sans-serif;
  - Liberation Serif Regular for serif;
  - Liberation Mono Regular for monospace.

  All are under SIL OFL 1.1.
- Do not build crop or selection export in P39. They are left to P40, the pages and print row.

The advisors agreed on these, so the lead went ahead:
- copy the whole drawing to the clipboard, reusing the export's consent;
- name the unsupported raster formats.

## How the scope is read

| Scope item | Reading |
|---|---|
| "지정 DPI" (chosen dpi) | `dpi` from 72 to 600, default 96. One pt is dpi/72 px. |
| "배경·alpha" (background, alpha) | `background` is `transparent` (alpha kept) or `white`. |
| "crop" | Not built (user decision). The PNG is always the whole drawing, cropped tight to the SVG view box. Region and page selection go to P40. |
| "클립보드 이미지 복사" (clipboard image copy) | Copy PNG image in the web Export card writes the prepared, accepted picture as `image/png` through `ClipboardItem`. |
| "추가 raster 형식은 포맷별 지원 상태로 표시" (show each extra raster format's support status) | `jpeg`, `jpg`, `gif`, `bmp`, `tiff`, `tif` and `webp` are refused as `unsupported_format`, and the format description says other raster formats are unsupported. |

## Criterion → evidence

| Criterion | Evidence |
|---|---|
| Size | The exact IHDR size comes from the dpi, and pixel caps are refused before allocation. Tests: `crates/providers/tests/raster_png.rs` and `crates/application/tests/png_export.rs`. |
| Transparency | Corners of a transparent picture and a white picture (`raster_png.rs`), and the web background setting (`web-png-export-client-check.mjs`). |
| Font fallback | Face choice and per-character fallback are tested in `raster_png.rs`. They are reported as `raster_font_substituted`; characters no bundled face has are reported as `raster_glyph_missing` (`png_export.rs`). |
| Sharpness | Picture size follows the dpi, and a known filled pixel is checked at each scale (`raster_png.rs`). |
| Empty document | `png_empty_drawing` (`png_export.rs`, conformance `png-export-refused`). |
| Large-image limits | Refusals are `png_too_large` before allocation: more than 16,384 px on a side or 67,108,864 px in total. The whole reply must stay within 8 MiB (`png_export.rs`, including the reply-size boundary). |
| Vector and raster comparison kept separate | See the next section. |

## Comparison criteria: vector versus raster

- **SVG (vector)** is compared exactly:
  - byte-exact goldens for the markup;
  - structure checks;
  - the parity fixture against the web geometry, with numbers rounded to the hundredth (`svg_render.rs`, `parity.json`).
- **PNG (raster)** is never compared byte for byte across renderer versions. The tests check:
  - the exact pixel size;
  - transparent versus white corners;
  - sampled pixels within a small tolerance;
  - which bundled face draws text;
  - a SHA-256 of the decoded pixels, pinned to resvg 0.50.0, tiny-skia 0.12 and x86_64. Changing any of these changes the checksum, and the test then has to be reviewed, not blindly updated.
- **Files** (decoding, the PNG signature, base64 transport, the same bytes from HTTP and the CLI) are checked separately from the picture (contract smoke, browser smoke, conformance).

## Documented limits (not done)

- Crop and selection export are deferred to P40.
- Other raster formats are refused (`unsupported_format`).
- Clipboard image formats other than PNG are not supported.
- Text uses only the bundled faces. Weights and styles missing from the bundle are substituted and reported, and there is no font engine (P38b3).
- Font choice and fallback are predicted from usvg's rules. Recording the faces usvg actually uses during the parse is a follow-up.
- At the maximum size, rasterizing allocates about 268 MB on the request thread, with no time limit or cancel.
- The pinned pixel checksum is tied to resvg 0.50.0, tiny-skia 0.12 and x86_64.
