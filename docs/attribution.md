# Attribution

Every asset bundled in this repository (images, icons, fonts, data files) is listed here with its
author, source and license. `cargo xtask assets` fails if a file under `assets/` is missing from
this list.

The editor's user-interface icons are Kition Tessera's (`@kition/tessera/icons`, a dependency, not
files in this repository; Tessera's own NOTICE credits the sources of its icons). An icon Tessera
lacks is added to Tessera, not drawn in this repository.

## What may come into this repository

- Nothing is read, disassembled or copied from another vendor's product: not its application
  bundle, web bundle or network traffic (names and public listings only). Behaviour comes from
  public documentation, worked out with synthetic documents.
- No GPL, AGPL or LGPL code is copied.
- No icon, image, illustration, cursor, logo, template, UI kit, preset library, font file or
  screenshot of another product, or from any source whose license does not allow it, is added,
  copied, traced, redrawn or shipped; lookalike redraws included. Screenshots of other products
  are never committed, published or used as assets.
- Every image, icon, font or other asset is original work (Apache-2.0), OSI open source, public
  domain / CC0, or Creative Commons with redistribution allowed, and has a row below.
- Fonts live in [KitionAI/kition-resources](https://github.com/KitionAI/kition-resources), never in this
  repository (see "Fonts" below). Everything builds, tests and runs without them. No Noto CJK or
  Source Han: Chinese uses Droid Sans Fallback and Korean Nanum Gothic, files the kit brings.
- Demo and test content is synthetic or public domain; never personal photos or data.

## Assets in this repository

| Path | Author | Source | License | Notes |
|---|---|---|---|---|
| `examples/*.kdesign` | The Kition authors | Synthetic designs written by `bindings/wasm/examples/designs.rs` with the kit's engine from its example designs: invented copy and figures, shapes and icons drawn in code, no images or embedded fonts | Apache-2.0 | Text uses Inter (OFL, from kition-resources); no third-party artwork |
| `web/public/sample/Sample.kdesign` | upstream contributors (see NOTICE), modified by the Kition authors | Synthetic demo design (a hiking app's screens, components and variables) built through the engine's command API; invented copy, shapes and vectors drawn from scratch, no images or embedded fonts; saved in the kit's current form by `bindings/wasm/examples/designs.rs --settle` | MIT (see NOTICE) | Text uses Inter (OFL, from kition-resources or the system); no third-party artwork |
| `web/public/sample/libraries/Design System.kdesign`, `web/tests/fixtures/Design System v2.kdesign` | The Kition authors | Synthetic library files written by `bindings/wasm/examples/sample_library.rs` with the kit's engine: invented components, styles and variables, no images or embedded fonts | Apache-2.0 | Text uses Inter (OFL, from kition-resources or the system); no third-party artwork |
| `assets/readme/hero.png`, `assets/readme/see-1.png`, `assets/readme/see-2.png`, `assets/readme/see-3.png`, `assets/readme/see-4.png` | The Kition authors | Screenshot of Kition Design's editor on the showcase sample sales-analytics-dashboard, taken by `web/scripts/readme-shots.mjs` | Apache-2.0 | Invented names and figures; no third-party artwork |
| `assets/readme/made-1.png` | The Kition authors | Rendered by Kition Design from the showcase sample saas-landing-page | Apache-2.0 | kition-showcase `design/saas-landing-page/thumb.png` |
| `assets/readme/made-2.png` | The Kition authors | Rendered by Kition Design from the showcase sample habit-app-onboarding-flow | Apache-2.0 | kition-showcase `design/habit-app-onboarding-flow/thumb.png` |
| `assets/readme/made-3.png` | The Kition authors | Rendered by Kition Design from the showcase sample design-tokens-light-dark | Apache-2.0 | kition-showcase `design/design-tokens-light-dark/thumb.png` |
| `assets/readme/made-4.png` | The Kition authors | Rendered by Kition Design from the showcase sample button-component-set | Apache-2.0 | kition-showcase `design/button-component-set/thumb.png` |

## Fonts (not in this repository)

The kit draws with fonts of [KitionAI/kition-resources](https://github.com/KitionAI/kition-resources), whose own
`ATTRIBUTION.md` and license files are authoritative.

Inter (OFL-1.1) is compiled, unmodified, into the editor's engine and into the headless executable
(`crates/support/text/build.rs`). The other fonts are in neither, nor in the kit's packages:
`resources.lock.json` lists them, each with its license file, and the host brings both from the packages
it names, to the editor and to the headless executable: Droid Sans Fallback (Apache-2.0), Noto Sans Arabic
(OFL-1.1) and Nanum Gothic Regular (OFL-1.1, Copyright (c) 2010, NHN Corporation, with Reserved Font Names
Nanum and NanumGothic). The list has Inter too: the editor's own interface is set in it.
