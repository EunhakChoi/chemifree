# Third-party notices

Chemifree's independently authored code is MIT licensed. Dependencies retain their own licenses.

- The source in `apps/web/src/components/ui/`, the initial theme in `apps/web/src/index.css`, and the utility entry in `apps/web/src/lib/utils.ts` were generated from the official [shadcn/ui registry](https://github.com/shadcn-ui/ui) with shadcn CLI **4.22.1** (`select.tsx` and `switch.tsx` with 4.23.0), Base UI / Nova. Copyright (c) 2023 shadcn, MIT. [License](apps/web/public/licenses/shadcn-MIT.txt).
- The generated components use [Base UI](https://github.com/mui/base-ui). Copyright (c) 2019 Material-UI SAS, MIT. [License](apps/web/public/licenses/base-ui-MIT.txt).
- [Lucide](https://github.com/lucide-icons/lucide) icons are used under ISC, with MIT notices for icons derived from Feather. [Full notices](apps/web/public/licenses/lucide-ISC-MIT.txt).
- The unmodified [Geist](https://github.com/vercel/geist-font) variable font is supplied through `@fontsource-variable/geist` under SIL Open Font License 1.1. [Copyright and license](apps/web/public/licenses/geist-OFL-1.1.txt).

- The service bundles unmodified fonts for PNG export (`crates/providers/assets/fonts/`): [Geist](https://github.com/vercel/geist-font) 1.9.2 Regular and Medium (Copyright 2024 The Geist Project Authors) and [Liberation](https://github.com/liberationfonts/liberation-fonts) 2.1.5 Serif and Mono Regular (Copyright 2010 Google Corporation, Copyright 2012 Red Hat, Inc., Reserved Font Name Liberation), under SIL Open Font License 1.1. [Geist license](crates/providers/assets/fonts/Geist-OFL-1.1.txt), [Liberation license](crates/providers/assets/fonts/Liberation-OFL-1.1.txt).
- PNG rasterization uses [resvg](https://github.com/linebender/resvg) 0.50 (Apache-2.0 OR MIT) and its tiny-skia (BSD-3-Clause) and font dependencies, pinned in Cargo.lock.
- PDF export uses [krilla](https://github.com/LaurenzV/krilla) 0.8.2 and krilla-svg 0.8.1 (MIT OR Apache-2.0) with usvg/resvg 0.47 and their font and PDF dependencies (MIT, Apache-2.0, Unicode-3.0), pinned in Cargo.lock.

These license files are also copied to the web distribution at `/licenses/`. npm and Cargo dependencies are pinned in their lockfiles. No proprietary vendor code, chemical engines, or model datasets are distributed by this scaffold.
