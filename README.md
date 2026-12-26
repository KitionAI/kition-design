<div align="center">

# Kition Design

**Kition Design: an interface design editor, for people and AI agents**

Auto layout · Components · Styles and variables · Design checks · PNG, SVG and PDF export · MCP tools for agents

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-5645d4)](LICENSE)
[![npm: @kition/sdk/embed](https://img.shields.io/npm/v/@kition/sdk?label=%40kition%2Fsdk&color=5645d4)](https://www.npmjs.com/package/@kition/sdk)
[![KHP 202612](https://img.shields.io/badge/KHP-202612-5645d4)](https://github.com/kitharness/kitharness)
[![Engine: Rust](https://img.shields.io/badge/engine-Rust%20%2B%20WebAssembly-5645d4)](bindings/wasm)

[Use it in Kition](https://kition.ai) · [Embed it](#embed-it-in-your-app) · [Give it to your agent](#give-it-to-your-agent) · [Showcase](https://github.com/KitionAI/kition-showcase/tree/main/design) · [Developer docs](https://developer.kition.ai) · [KHP](https://github.com/kitharness/kitharness)

</div>

Screen designs usually live in a closed format, inside one app. You can share a link, but you
can't open the file with anything else. An AI agent sees the design only as a picture: it can
describe a screen, but it can't move a card or fix a color.

Kition Design keeps a design in an open `.kdesign` file of pages, frames, auto layout, components,
styles and variables. The editor you work in and the tools an agent calls run the same Rust engine
and the same commands. So an agent can read the layers, set a gap or fix what the design check
found, and you see the change on the canvas. A write that rests on something you have since
changed is refused, not lost.

<img src="assets/readme/hero.png" alt="The Design editor on a sales dashboard: the Layers panel, the canvas with the revenue chart card selected, and its auto layout settings on the right." width="100%" />

## What it does

### Why Design

- **Layouts that adjust themselves.** Auto layout stacks a frame's layers in a row or a column,
  hugs their content and spaces them evenly. Drag a padding or a gap on the canvas to change it.
- **Build once, reuse everywhere.** Make any layer a component and place instances of it. Each
  instance stays linked to its main component.
- **Styles and variables keep a design consistent.** Reuse fills and strokes as paint styles.
  Keep colors and sizes in variable collections with modes, such as Light and Dark, and bind them
  to layers.
- **Built for agents.** An agent reads the layers by id and edits them through the same commands as
  the editor. Each call reports exactly what changed, and the design check tells it what to fix.
- **A check that catches mistakes.** The check finds overflowing text, layers off the pixel grid,
  low contrast, and missing components, images, styles or variables.
- **Open source, in your page.** Apache-2.0, engine and editor. The engine is Rust, compiled to
  WebAssembly and run in a Web Worker, off your page's main thread.

### See it

<table>
<tr>
<td width="50%"><img src="assets/readme/see-1.png" alt="A row of four KPI cards selected, with the 20 pixel gap between two cards highlighted and the Auto layout section showing a horizontal row with a fixed gap." /><br /><b>Auto layout</b>: cards share a row's width; hover a gap or a padding and drag it.</td>
<td width="50%"><img src="assets/readme/see-2.png" alt="An order's status pill turned into the component Status pill, listed under Local components in Assets, with an instance of it selected in another order row." /><br /><b>Components and instances</b>: make a component, then place instances of it from Assets.</td>
</tr>
<tr>
<td width="50%"><img src="assets/readme/see-3.png" alt="The color picker open on the highlighted bar of the revenue chart, with its hue, opacity, hex value and the colors used on the page." /><br /><b>Fills and colors</b>: pick a color, or reuse one already on the page.</td>
<td width="50%"><img src="assets/readme/see-4.png" alt="The Local variables window with a Theme collection: five color variables and two number variables, each with a Light and a Dark value." /><br /><b>Variables with modes</b>: one value per mode, bound to fills, corners and gaps.</td>
</tr>
</table>

### Made with Design

<table>
<tr>
<td width="25%"><a href="https://github.com/KitionAI/kition-showcase/tree/main/design/saas-landing-page"><img src="assets/readme/made-1.png" alt="A landing page for an invented team tool, with a headline, a product card, a feature row and a closing call to action." /></a></td>
<td width="25%"><a href="https://github.com/KitionAI/kition-showcase/tree/main/design/habit-app-onboarding-flow"><img src="assets/readme/made-2.png" alt="Three onboarding screens of a habit app: build tiny habits, keep your streak, and gentle nudges." /></a></td>
<td width="25%"><a href="https://github.com/KitionAI/kition-showcase/tree/main/design/design-tokens-light-dark"><img src="assets/readme/made-3.png" alt="Theme tokens: seven color variables with light and dark values, beside a card drawn in both modes." /></a></td>
<td width="25%"><a href="https://github.com/KitionAI/kition-showcase/tree/main/design/button-component-set"><img src="assets/readme/made-4.png" alt="A button component set in three types and three states, with instances of it in a dialog and a toolbar." /></a></td>
</tr>
</table>

Every sample is built with Design's own commands. [See all of them](https://github.com/KitionAI/kition-showcase/tree/main/design).

### Formats

| Opens | Creates | Exports |
| --- | --- | --- |
| `.kdesign`; `.fig`, `.sketch` (read-only) | `.kdesign` | `.png`, `.jpg`, `.webp`, `.svg`, `.pdf`, `.xml`, `.fig` (experimental), `.mp4` |

Design edits and saves `.kdesign` files. A `.fig` or `.sketch` file opens read-only, as a
best-effort import: Design reads its pages, layers, auto layout, components, styles and
variables, and never writes over the file. File ▸ Save as Kition design writes the design as a
`.kdesign` beside it and opens that file, where editing goes on. Exporting to `.fig` (experimental)
is only an export. The `.fig` import has been tested only on files built for the tests.

## Quick start

### Use it in Kition

Open a `.kdesign` file in Kition and it opens in this editor. Kition's agent edits the same file
with the kit's `design_*` tools. [Download Kition](https://github.com/KitionAI/kition/releases/latest).

### Embed it in your app

Design's editor is a static package you host yourself, mounted into your page with the Kition
SDK's [`@kition/sdk/embed`](https://www.npmjs.com/package/@kition/sdk). You keep the files and the
users; the editor reads and writes through the functions you give it.

1. Get the editor package from npm, `@kition/design` (`npm pack @kition/design`), and
   serve its `design-ui/` folder as static files on its own origin, with the headers in the
   [embed reference](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/reference/embed.md).
2. Install the SDK and mount the editor:

```sh
npm install @kition/sdk
```

```ts
import { KitionEmbed } from '@kition/sdk/embed'

const editor = await KitionEmbed.mount(document.getElementById('design')!, {
  kit: { id: 'kit.design', url: 'https://kits.example.com/design-ui/' }, // the package you host
  file: { id: 'dashboard', name: 'Dashboard.kdesign' },
  storage: {
    read: async (id) => api.read(id),                    // { bytes, version }
    write: async (id, bytes, { expectedVersion }) =>     // refuse a stale version
      api.write(id, bytes, expectedVersion),             // { version }
  },
})
```

Every save carries the version it read, so an edit made elsewhere is never written over. The
[embed guide](https://github.com/KitionAI/kition-sdk/blob/main/docs/sdk/embed.md) covers identity,
checks and the rest.

### Give it to your agent

The engine also runs headless, and `kition`, the Kition SDK's command line, serves it as MCP tools
(`design_inspect`, `design_run`, `design_check`, `design_export`, ...) on a folder of designs, for
any MCP client. Nothing is compiled: you need neither Rust nor the Kition app. Install `kition`,
then connect your agent in the folder:

```sh
npm install -g @kition/cli        # Node.js 20 or later; gives the kition command
kition agent add claude           # or codex, cursor: registers kition's MCP server
```

Without installing it:
`claude mcp add kition -- npx -y @kition/cli mcp --workspace "$PWD"`. Without Node.js, install
`kition` with `curl -fsSL https://unpkg.com/@kition/cli/dist/install.sh | sh`
(Windows: `irm https://unpkg.com/@kition/cli/dist/install.ps1 | iex`)
and run the same `kition agent add`.

`kition` holds no kit. The first time the agent opens a `.kdesign` file, through the `kit_inspect`
tool the server offers until Design is installed, `kition` downloads Design's headless executable
into `~/.kition/kits` and the design tools appear. `kition kit install design` downloads it ahead of
time, and `kition kit upgrade` moves it to the newest version. Claude Desktop, Cursor, Codex and the
other commands are in the SDK's
[agent guide](https://github.com/KitionAI/kition-sdk/blob/main/docs/sdk/agent.md#connect-your-agent)
and [`kition` guide](https://github.com/KitionAI/kition-sdk/blob/main/docs/sdk/cli.md). To run a
build of your own (working on the kit itself), see
[docs/development.md](docs/development.md#build-and-test).

A real session on a copy of the dashboard sample, abridged. The agent raises the revenue figure
and widens the gap between the KPI cards:

```text
> design_inspect {"path":"dashboard.kdesign"}
Opened `dashboard.kdesign`: 3000 × 2000
{…,"details":{…,"kind":"design","layers":134,"name":"sales-analytics-dashboard",
  "pages":[{"id":"page:1","layers":1,"name":"Page 1"}],…},…,"revision":"pke0",…}

> design_run {"path":"dashboard.kdesign","basis":"pke0","steps":[
    {"command":"node.set","params":{"ids":["shape:8087492137844769"],"props":{"text":"£1.91m"}}},
    {"command":"node.set","params":{"ids":["shape:8087492137844766"],"props":{"layout":{"gap":24}}}}]}
Ran 2 commands on `dashboard.kdesign` (saved): 3000 × 2000 Changes: objects 6 changed.
{"changes":{"changed":[{"edits":[{"after":24,"before":20,"field":"layout.gap"}],…},
  {"edits":[{"after":266,"before":269,"field":"frame.width"},…],…,"id":"shape:8087492137844767",…},
  {"edits":[…,{"after":"£1.91m\n","before":"£1.84m\n","field":"text"},…],…},…],
  "created":[],"deleted":[],"moved":[]},…,"revision":"pke1","saved":true}

> design_check {"path":"dashboard.kdesign","basis":"pke1"}
Checked `dashboard.kdesign`: the kit found nothing wrong.

> design_export {"path":"dashboard.kdesign","to":"dashboard.png"}
Exported `dashboard.kdesign` as PNG to `dashboard.png` (140943 bytes).
```

The ids come from `design_inspect` with `target: {"id": "page:1"}`, which lists the page's layers.
The receipt names every layer the run changed: the row's gap, the text, and the four cards that
auto layout narrowed to make room. The agent's guide is [agent/guide.md](agent/guide.md).

## Maturity

Version 0.2.2026122601 · KHP 202612, conformance level `agent-ready`.

| Works today | Partly there | Not yet |
| --- | --- | --- |
| Frames, shapes and text | Prototyping: interactions and flows | Live sharing from the editor (the Share button is off; co-editing goes through Kition) |
| Auto layout that hugs its content | Dev Mode: inspect, code and measurements | Plug-ins and widgets |
| Components and instances | Comments and version history | Spell check |
| Fills, strokes, shadows, paint styles and looping video fills | Vector editing and boolean operations | Sound in prototypes |
| Variables bound to properties | `.fig` and `.sketch` import | Checks against real-world `.fig` files |

Known gaps: [docs/gaps.md](docs/gaps.md). What's next: [docs/roadmap.md](docs/roadmap.md).

## Build and contribute

Build and test instructions are in [docs/development.md](docs/development.md). Read
[CONTRIBUTING.md](.github/CONTRIBUTING.md) before opening a pull request, and ask questions in
[Discussions](https://github.com/KitionAI/kition/discussions) or on [Discord](https://discord.gg/xKu4UZp3q8).

<!-- kition-family:begin (generated by kition-sdk from templates/community/repositories.json, its family; edit the data there, not this text) -->
## The Kition family

Kition is the open pro suite for AI: 16 kits, editors that people and AI agents use on the same files, and the products around them ([all repositories](https://github.com/KitionAI)).

| Product | What it is | Links |
| --- | --- | --- |
| Kition Desktop | The open pro suite for AI: 16 editors and an agent in one desktop app | [GitHub](https://github.com/KitionAI/kition) · [kition.ai](https://kition.ai) |
| Kition Showcase | Sample files for every kit | [GitHub](https://github.com/KitionAI/kition-showcase) · [kition.ai/showcase](https://kition.ai/showcase) |
| Kition SDK | Put Kition's editors in your product, and give the same files to your AI agent | [GitHub](https://github.com/KitionAI/kition-sdk) · [developer.kition.ai](https://developer.kition.ai) |
| `kition` command line | Install kits on demand and run them for your agent: `npx @kition/cli` | [developer.kition.ai](https://developer.kition.ai) · [Guide](https://github.com/KitionAI/kition-sdk/blob/main/docs/sdk/cli.md) |
| Kition One | A self-hosted team workspace built on Kition's kits, with real-time co-editing | [one.kition.ai](https://one.kition.ai) |
| Kit Harness Protocol (KHP) | The open protocol between a kit and its host | [GitHub](https://github.com/kitharness/kitharness) · [kitharness.org](https://kitharness.org) |
| Kition Tessera | The design system for kits | [GitHub](https://github.com/KitionAI/kition-tessera) · [tessera.kition.ai](https://tessera.kition.ai) |
| Kition Universe | A 3D map of the kits and what they make | [GitHub](https://github.com/KitionAI/kition-universe) · [universe.kition.ai](https://universe.kition.ai) |
| Kition Resources | The open fonts and the recordings of instruments the editors use | [GitHub](https://github.com/KitionAI/kition-resources) |

| Product line | Kits |
| --- | --- |
| Office | [Note](https://github.com/KitionAI/kition-note) · [Table](https://github.com/KitionAI/kition-table) · [Board](https://github.com/KitionAI/kition-board) · [Doc](https://github.com/KitionAI/kition-doc) · [Sheet](https://github.com/KitionAI/kition-sheet) · [Slide](https://github.com/KitionAI/kition-slide) · [PDF](https://github.com/KitionAI/kition-pdf) · [HTML](https://github.com/KitionAI/kition-html) |
| Design | [Photo](https://github.com/KitionAI/kition-photo) · [Vector](https://github.com/KitionAI/kition-vector) · [Layout](https://github.com/KitionAI/kition-layout) · **Design** |
| Media | [Film](https://github.com/KitionAI/kition-film) · [Motion](https://github.com/KitionAI/kition-motion) |
| Engineering | [CAD](https://github.com/KitionAI/kition-cad) · [Scene](https://github.com/KitionAI/kition-scene) |
<!-- kition-family:end -->

## License

Apache-2.0 ([LICENSE](LICENSE)). Third-party licenses and notices are listed in [NOTICE](NOTICE)
and [docs/attribution.md](docs/attribution.md).

Portions of this kit are derived from a project dual-licensed under MIT or Apache-2.0, used here
under the MIT License and credited in [NOTICE](NOTICE).
