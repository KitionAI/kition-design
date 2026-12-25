# Kition Design architecture

> **Last reviewed:** 2026-11-17 · **Last updated:** 2026-11-17

How Kition Design is built today. Engine first, a thin editor, everything a command; a
data model (a scene graph of frames with auto layout, components and variables).

## Crates and layers

`cargo xtask layers` enforces the layering (`tools/xtask/src/layers.rs`): a crate may depend only on
lower layers, and no crate below L6 may depend on a UI toolkit or a networking crate.

| Layer | Crate | Role |
|---|---|---|
| L0 | `kition-design-geom` | Affine transforms, shape path builders (rounded and smoothed corners, polygons, stars, arcs) on kurbo |
| L0 | `kition-design-color` | Colours (HSB/HSL, LCH/OKLCH, hex/CSS, Display P3), paints (solid, gradients, image), blend modes |
| L1 | `kition-design-doc` | Document model: pages, node tree in a persistent map (its own `pmap`: a copy-on-write B+ tree, stable ids), properties, components, styles, variables, prototype data, comments, versions. Serde everywhere |
| L2 | `kition-design-layout` | Auto layout (horizontal, vertical, wrap, grid; hug/fill/fixed; min/max), constraints, layout grid geometry |
| L2 | `kition-design-text` | Font database (optional embedded kition-resources + system scan), shaping (harfrust), bidi, line layout, glyph outlines (skrifa), variable fonts |
| L2 | `kition-design-collab` | The upstream application's own sync model and wire messages (synced objects, change sets, server ordering), used by the engine's `sharing/` modules, the library server and the plugin directory. It is off in Kition and not how people edit together: Kition's live editing is the KDM state's ordered changes ([`kdm.md`](features/kdm.md), "Ordered editing") |
| L2 | `kition-design-kdm` | Kition's own: the `kit.design` KDM schema and the bridge between the document and a KDM state (diff writes, reads, repairs, the `.kdesign` KDM state entries); the engine's `kdm` module drives it (engine contract 2, [`kdm.md`](features/kdm.md)) |
| L2 | `kition-design-plugin` | Plugin manifest and the WebAssembly sandbox (wasmi, metered, memory cap, no file system, network or clock) |
| L2 | `kition-design-pathops` | Booleans (linesweeper), outline stroke with alignment, arrowheads |
| L3 | `kition-design-render` | Scene → pixels on tiny-skia (CPU): isolated layers for opacity/blend/effects, clips, masks, shadows, blurs (uniform, progressive, background), noise, texture, glass, text; banded in parallel; retained rendering of only what changed; levels of detail when zoomed out |
| L3 | `kition-design-format` | Native `.kdesign` (the container: `mimetype`, `meta.json`, `content.json` with the KDM content, the published library; images are the host's assets), local library files, versions, REST API file JSON import (`rest/`) |
| L4 | `kition-design-svg` | SVG export and import (usvg) |
| L4 | `kition-design-pdf` | PDF export (krilla) with print options |
| L4 | `kition-design-vectordrawable` | Android Vector Drawable (XML) export: baked path data, gradients through `aapt:attr`, clip groups, compatibility modes and warnings |
| L5 | `kition-design-engine` | Sessions, undo history (`Arc` snapshots), the command registry (`cmd/*`, `spec!`), pointer tools and vector edit mode, snapping and measuring, components sync, libraries, prototype runtime, Dev Mode code generation, the menu catalog (`catalog.rs`) and the keymap (`keymap.rs`), a panic guard |
| L6 | `kition-design-kit` (`bindings/wasm`) | The engine behind kition-sdk's `KitDocument` contract, compiled to WebAssembly for the editor: commands, queries, tools, overlays, rendering, the KDM collaboration members |
| L6 | `kition-design` (`bindings/headless`) | The headless kit executable: the same document served over the Kit Protocol for agents; it never shows a window |
| tools | `xtask` | `ci`, `test`, `layers`, `assets`, `parity`, `version`, `wasm`, `eval` |
| editor | `web/` (not a crate) | The kit's editor: a React app on kition-sdk's `@kition/sdk/editor` that runs the WebAssembly engine in a worker; a host shows it in an iframe over the Kit UI protocol ([`web/README.md`](../web/README.md)) |

## Data model

A `Document` holds pages, a persistent map of nodes (frames, groups, sections, rectangles,
ellipses, polygons, stars, lines, vector networks, text with styled runs, boolean groups,
components, component sets, instances, slices), styles, variable collections, comments, versions
and images by hash. Instances keep their main's id and per-layer overrides; the engine keeps their
materialised children in sync when a main changes (directly for value, size and add/remove edits,
by a rebuild otherwise). Snapshots are cheap (`Arc` and structural sharing), which gives unlimited
undo with one step per gesture.

## Commands: one path for every surface

Every user-visible behaviour is a command in `crates/engine/engine/src/cmd/*` (615 ids)
with an id, label, parameter docs and undo flag. The editor's menus (generated from the catalog),
keyboard shortcuts and Actions palette, and the headless kit executable (`bindings/headless`) that
agents drive, all dispatch the same ids. Commands never open dialogs themselves; they request UI,
and the editor shows the dialog.
`cargo xtask parity` measures the catalog's coverage ([`parity-checklist.md`](parity/parity-checklist.md)).

## Rendering

The CPU renderer is the single source of pixels for the canvas and exports. In the editor the
engine runs in a Web Worker; overlays (selection, handles, guides, labels) leave the engine as
data (`bindings/wasm/src/overlays.rs`) and the editor draws them over the rendered page
(`web/src/canvas/`), never into its pixels. The renderer can keep its last image and re-render
only what changed (`crates/render/render/src/retained.rs`); the kit's binding draws each view the
editor asks for whole, on one thread in the browser (`bindings/wasm/src/render.rs`). SVG and PDF export walk the same scene
and embed rasters where those formats can't express an effect.

## File I/O

`.kdesign` is the native format. In the editor, files are read and written only through the host.
Imports: `.fig` and `.sketch` (best effort), REST API file JSON with variables and images, SVG,
raster images, clipboard content. Exports: PNG, JPG, WebP, SVG, PDF, code
([`file-format-parity.md`](parity/file-format-parity.md)).

## The `.kdesign` file

A `.kdesign` is the Kition document file of kition-sdk's `KitModel` (M25 to M27), read and written
by kition-sdk's `kition-container` (`crates/formats/format/src/container.rs`): a stored `mimetype`
(`application/vnd.kition.design+zip`) first, then `meta.json` (`format` `kition.design`, `kit`
`kit.design`) and `content.json`, the `kit.design` KDM state's content. It holds no image bytes (an
image is an asset reference, M30, whose bytes the host keeps), no history and no thumbnail. No host
keeps attachments for the headless kit, so what it writes is a **package**
(`kition_design_format::package_every_file`; kit-assets standard K3, K4): one `assets/<sha256>` entry
more for each image the content or the library names, and its blob bundles hold the same bytes, so an
agent's draft keeps its pictures. A copy counts only while its bytes hash to its name. A file opened
from a package saves as one again, in the editor too. Errors are `not-a-design`,
`damaged` and `newer-version`. The same document saved again has the same entries, in the same
order, with the same compression methods and the same uncompressed bytes; the compressed bytes
depend on the DEFLATE implementation of the build that wrote them.

Two more entries are this kit's own, written when the document is published as a library and kept
in their place after the three above:

| Entry | Content |
| --- | --- |
| `library/manifest.json` | The library's manifest: its id, name, description and what it offers (components, styles, variable collections and variables, each by id and name) |
| `library/content.json` | The published snapshot of the library, as KDM content of its own (the same encoding as `content.json`); a file that uses the library reads only these two entries |

Any other entry with a safe name is kept byte for byte and written back. On top of what the shared
container refuses, the kit refuses a file of its earlier layout as `damaged` (`kdm/` entries,
image bytes under `images/` or `library/images/`, the library as `library/document.json`) and never
writes such an entry.

### Stored values

Every value the file holds (a register, a paint or effect, a text mark, the library's entries)
follows `KitModel` M28: member names and words are lower camel case (`scaleMode`, `"easeOut"`);
a value that is one of several shapes names its shape by `kind` (a node kind
`{"kind":"frame"}`, a paint `{"kind":"gradient","shape":"linear",…}`, an effect, a trigger, a
transition, an easing `{"kind":"customBezier","x1":…}`, an action, an expression, a variable's
value `{"kind":"color","color":{…}}`, a line height `{"kind":"ratio","ratio":1.5}`, an export
size `{"kind":"width","value":64}`); a member that is not set is left out, never `null`.
Command answers give a layer's variety as its stored `kind` (`frame`, `booleanOp`), the word
`node.add` takes; only the plug-in API names node types in upper case (`FRAME`,
`BOOLEAN_OPERATION`).

- **Units.** Lengths and positions are pixels, the canvas's own unit (a design has no physical
  size until it is exported); angles are degrees, clockwise (an ellipse's arc too: the engine
  holds radians and converts when it stores); opacity, gradient stop positions, image adjustments
  and a line height or letter spacing given as a share of the font size are fractions (1 is
  100 %; the engine holds the share as a percentage); durations and delays are whole milliseconds (`duration`,
  `delay`, an `afterDelay` trigger's `delay`).
- **Images.** An `Image` object is the image's `key` (the id paints name it by: an image paint's
  `image` member; the SHA-256 of the bytes when the engine had them), its `asset`, the shared asset
  reference `{"asset":"kition-asset:<sha256>","mime":"image/png","size":<bytes>}` (M30), and its
  pixel `width` and `height`.
- **Kept entries.** `library/manifest.json` and `library/content.json` (above) are the only
  entries the kit gives meaning to beyond the three of the shared container.

## The editor

`web/` draws the kit's own editor on `@kition/sdk/editor`: the toolbar, the Layers and Assets
panel, the canvas, and the Design, Prototype and Dev panels. A host (Kition, or `web/dev.html` for
development) shows it in an iframe and talks to it over the Kit UI protocol (`kition-kit-ui/1`).
The editor is thin: panels read engine state (`inspect`, queries) and act through engine commands.
It is styled only with the host's theme tokens, Kition Tessera (`@kition/tessera/ui`) and
kit-editor components. Labels and command titles are translated by the catalogs in
`web/src/i18n/` and, where those lack a label, by `PHRASES` in `web/src/strings.ts`. Files go
only through the host. Tools run in the engine (`KitTools`): pointer, key and text events in;
requests, overlays and a cursor out.

## Never crash

A panic kills the editor's worker, so shipped code never panics:

- Workspace lints (`Cargo.toml`, `[workspace.lints.clippy]`) deny `unwrap()`, `expect()`,
  `panic!`, `unreachable!`, `todo!` and `unimplemented!`; tests may use them (`.clippy.toml`).
  Shipped code returns `Result`/`Option`, uses `.get()` for data-derived indexes, slices strings
  only at char boundaries, checks that floats are finite and caps sizes.
- `unsafe_code = "forbid"` workspace-wide.
- `kition_design_engine::guard` turns a panicking command into `EngineError::Internal` and rolls
  the document back. It is a safety net, not a substitute for `Result`.
- Every crash fix comes with a regression test. The engine has a junk-parameter sweep over every
  command (`crates/engine/engine/src/tests.rs`): extend the fuzz and sweep tests when you add a
  parser or a command.

Two more rules hold everywhere: all date and time conversion goes through `chrono` (no
hand-rolled calendar code), and the engine always builds to WebAssembly (`cargo xtask wasm`).

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-11-17 | major | First public version |
