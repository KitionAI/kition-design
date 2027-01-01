<div align="center">

# Kition Design

**Kition Design: make posters, covers and social posts, for people and AI agents**

Posters · Logos · Posts · Covers · Invitations · Cards · AI · Other sizes · PNG, JPEG, SVG and PDF · MCP tools for agents

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-5645d4)](LICENSE)
[![KHP 202612](https://img.shields.io/badge/KHP-202612-5645d4)](https://github.com/kitharness/kitharness)
[![Engine: Rust](https://img.shields.io/badge/engine-Rust%20%2B%20WebAssembly-5645d4)](bindings/wasm)

[Give it to your agent](#give-it-to-your-agent) · [Kition](https://kition.ai) · [Developer docs](https://developer.kition.ai) · [KHP](https://github.com/kitharness/kitharness)

</div>

The poster is done, and then it is wanted as a square, a banner and a story. The date changes, and
now there are four files to mend. Or an AI model drew it, and the date is part of the picture.

Kition Design keeps a design as layers in a `.kdesign` file on your disk: words stay words. The same design
in another size follows the first, so a new date is written once. An AI agent works in the same file
through the same engine, and what it makes you can go on editing by hand.

For websites and apps, see [Kition Mockup](https://github.com/KitionAI/kition-mockup), which had this name
before.

<img src="assets/readme/hero.png" alt="The Design editor: at the left ready posters to begin with, beside them the one that was picked, for an autumn market, as a poster, a square post and an article cover." width="100%" />

## What it does

### Why Design

- **Begin with a sentence.** Tell the agent what you are making. It writes the words, picks an arrangement and
  colors, and puts a finished page in the open design, where you can change all of it.
- **Or with a ready design.** Take a poster, logo, post, cover, invitation or business card and change its words.
  Another arrangement or other colors are one press away and keep what you wrote.
- **One design, many sizes.** Make a page in more sizes at once. Each follows the first until you
  change something there, and then only that is its own.
- **Words that stay words.** Write on the page where the text lies. Chinese, Japanese, Korean and Latin
  break into lines by their own rules. Arabic and Hebrew run from right to left, in a font of your own:
  the kit brings none for them.
- **Layouts that hold.** Put a heading, a date and a place in a frame that lays them out. When the
  words get longer, the rest makes room.
- **Your brand, once.** Name your colors and text styles, and change them everywhere at once.
- **The same picture everywhere.** The editor, the agent's preview and the exported file are drawn by
  one engine, with the same fonts on every machine.
- **Built for agents.** An agent makes a whole design in one run that happens completely or not at
  all, looks at a picture of it, and gets a list of what is wrong, most with a fix to run as it is.
- **Your file, open source.** A design is a `.kdesign` file you keep. Engine and editor are Apache-2.0.

### See it

<table>
<tr>
<td width="50%"><img src="assets/readme/start.png" alt="The start of a new design: the question What are you making? with ready posters below it." /><br /><b>The start</b>: a design that is ready to change, or an empty page.</td>
<td width="50%"><img src="assets/readme/sizes.png" alt="The Another size dialog, with sizes for posts, covers, print and screens; Square post and Article cover are chosen." /><br /><b>Other sizes</b>: choose as many as you need, and each is made from the page you are on.</td>
</tr>
<tr>
<td colspan="2"><img src="assets/readme/one-design.png" alt="A flask advertisement with a headline, two lines of facts and a price, as a square, in portrait and as a wide picture for a link: the same words, colors and bottle, placed anew for each." /><br /><b>One design</b>: the first page, and the sizes made from it.</td>
</tr>
</table>

### Formats

| Opens | Creates | Exports |
| --- | --- | --- |
| `.kdesign` | `.kdesign` | `.png` `.jpg` `.svg` `.pdf` |
| `.svg` | | `.png` `.jpg` `.svg` `.pdf` |

An `.svg` stays an `.svg`: it is saved over itself, with only the elements you changed written anew. Unchanged, it is
the same file. It has one page; a design with more is a `.kdesign` file.

Into an open design, `file.import` brings `.svg` as layers that can be changed, and `.pdf`, `.ai` (saved with its
PDF), `.png`, `.jpg`, `.webp` and `.gif` as pictures.

## Quick start

### Give it to your agent

Build the headless executable ([docs/development.md](docs/development.md)) and serve it to an agent
with the Kition SDK's
[`kition` command line](https://github.com/KitionAI/kition-sdk/blob/main/docs/sdk/cli.md). The agent
gets the `design_*` tools on a folder of designs; its guide, with examples to run as they are, is
[agent/guide.md](agent/guide.md).

## Maturity

Version 0.2.2026123007 · KHP 202612, aimed at conformance level `agent-ready`. It is new: every change is
tested in Chromium and WebKit.

| Works today | Partly there | Not yet |
| --- | --- | --- |
| Texts, shapes, pictures, QR codes, frames and groups, by commands and by hand<br />Layouts in rows and columns<br />Ready designs and logos, other arrangements and colors at a press<br />Brand colors and text styles<br />Checks of a design<br />PNG, JPEG, SVG and PDF<br />Importing SVG as layers | Designs from a sentence: how good they are with each AI model is not measured yet<br />Other sizes: a very different shape needs a look<br />Importing PDF: each page as a picture<br />Fonts: no Chinese serif | Importing PSD and PPTX as layers<br />Comments and live co-editing<br />Print marks and CMYK<br />Animation |

Known gaps: [docs/gaps.md](docs/gaps.md). What's next: [docs/roadmap.md](docs/roadmap.md).

## Build and contribute

[Compare eight sizes of a page](web/tests/measure/README.md) with its original, including the showcase
and every ready page in English and Chinese.

Build and test instructions are in [docs/development.md](docs/development.md). How the kit is built
is in [docs/architecture.md](docs/architecture.md), and how it is tested in
[docs/quality.md](docs/quality.md).

<!-- kition-family:begin (generated by kition-base from templates/community/repositories.json, its family; edit the data there, not this text) -->
## The Kition family

Kition is the open pro suite for AI: 16 kits, editors that people and AI agents use on the same files, and the products around them ([all repositories](https://github.com/KitionAI)).

| Product | What it is | Links |
| --- | --- | --- |
| Kition Desktop | The open pro suite for AI: 16 editors and an agent in one desktop app | [GitHub](https://github.com/KitionAI/kition) · [kition.ai](https://kition.ai) |
| Kition Showcase | Sample files for every kit | [GitHub](https://github.com/KitionAI/kition-showcase) · [kition.ai/showcase](https://kition.ai/showcase) |
| Kition SDK | Put Kition's editors in your product, and give the same files to your AI agent | [GitHub](https://github.com/KitionAI/kition-sdk) · [developer.kition.ai](https://developer.kition.ai) |
| `kition` command line | Install kits on demand and run them for your agent: `npx @kition/cli` | [developer.kition.ai](https://developer.kition.ai) · [Guide](https://github.com/KitionAI/kition-sdk/blob/main/docs/sdk/cli.md) |
| Kition One | A self-hosted team workspace built on Kition's kits, with real-time co-editing; in development | [one.kition.ai](https://one.kition.ai) |
| Kit Harness Protocol (KHP) | The open protocol by which an AI agent uses a kit | [GitHub](https://github.com/kitharness/kitharness) · [kitharness.org](https://kitharness.org) |
| Kition Base | What Kition's kits are built on: the engine contract, the data model, the protocols and the editor | [GitHub](https://github.com/KitionPkg/kition-base) |
| Kition Tessera | The design system for kits | [GitHub](https://github.com/KitionAI/kition-tessera) · [tessera.kition.ai](https://tessera.kition.ai) |
| Kition Universe | A 3D map of the kits and what they make | [GitHub](https://github.com/KitionAI/kition-universe) · [universe.kition.ai](https://universe.kition.ai) |
| Kition Resources | The open fonts and the recordings of instruments the editors use | [GitHub](https://github.com/KitionAI/kition-resources) |

| Product line | Kits |
| --- | --- |
| Office | [Note](https://github.com/KitionAI/kition-note) · [Table](https://github.com/KitionAI/kition-table) · [Board](https://github.com/KitionAI/kition-board) · [Doc](https://github.com/KitionAI/kition-doc) · [Sheet](https://github.com/KitionAI/kition-sheet) · [Slide](https://github.com/KitionAI/kition-slide) · [PDF](https://github.com/KitionAI/kition-pdf) · [HTML](https://github.com/KitionAI/kition-html) |
| Design | [Photo](https://github.com/KitionAI/kition-photo) · **Design** · [Mockup](https://github.com/KitionAI/kition-mockup) |
| Media | [Film](https://github.com/KitionAI/kition-film) · [Motion](https://github.com/KitionAI/kition-motion) · [Music](https://github.com/KitionAI/kition-music) |
| Engineering | [CAD](https://github.com/KitionAI/kition-cad) · [Scene](https://github.com/KitionAI/kition-scene) |
<!-- kition-family:end -->

## License

Apache-2.0 ([LICENSE](LICENSE)). Third-party licenses and notices are listed in [NOTICE](NOTICE)
and [docs/attribution.md](docs/attribution.md).

The designs you make with Kition Design are yours.
