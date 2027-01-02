# Changelog

Changes to Kition Design, newest first. A version is the `version` in `kit.json`.

## Unreleased

## 0.2.2027010117

- Changes since 0.2.2027010100.

## 0.2.2027010100

- When a hand-built page changes size, stripes in a stretched frame and rows of tiles across the page
  reach both edges again, except where the new arrangement puts something beside the tiles. Figures on each
  tile keep their proportions.

- A [measurement tool](web/tests/measure/README.md) compares the original and eight other sizes on contact
  sheets. It includes twenty original test designs and forty English and Chinese briefs for manual evaluation.

- The design check points out an empty side, a band that no longer reaches across another size and
  individual letters that disappear against the color behind them.

- `page.adapt` can fit a program beside a heading and a sign-up code on a wide page. A heading beside
  a round illustration can stay on its own side. Rings stay round even when their boxes reach both
  edges. The answer asks for a review when the finished page has trouble such as hidden words,
  a lost heading or a QR code with very small modules.

## 0.2.2026123007

- The editor has no AI of its own any more: the AI tab, the box on the start page, Rewrite over a chosen text and the
  picture drawn from a sentence are gone. Ask the agent, which makes and changes the page with the same commands.

## 0.2.2026122914

- `page.compose` makes a finished page of words, for an agent and in the editor alike: it takes an arrangement and a look
  by name and sets sizes, places, letters and colors, on a page of any size. `arrangement.list` says what each is good
  for and how many facts it has room for, and `page.recolor` changes the colors of a page and keeps its words.
- `text.set` with `fit` keeps a heading in the room it has when its words change or its letters get larger: lines end
  between words, and letters get smaller only where the longest line would be too wide. A title typed longer goes on in
  the next line.
- A button goes with its words when they are deleted.
- What AI makes and changes stays on the page and says all it was given: only arrangements with room for the words are
  offered, a number that is the message is large, and colors no look has can be asked for.

## 0.2.2026122913

- The kit: designs (`.kdesign`) of pages with texts, shapes, pictures, QR codes, frames that lay out their
  layers, and groups; brand colors and text styles; `design_check`; pictures of a page or a layer; PNG, JPEG,
  SVG and PDF; the headless executable.
- `page.adapt` makes the same design in another size. What is on it follows the first page until it is set there.
  With `ids` only some layers go along.
- `file.import` brings in other files. An SVG becomes shapes, texts and pictures that can be changed; each page of a
  PDF, or of an AI file saved with its PDF, a picture on a page of its size. In the editor: File ▸ Import…, or drop the
  file on a page.
- An `.svg` file is opened itself and saved as an SVG: only the elements that changed are written, nothing of the kit
  goes into the file, and one nobody changed is the same bytes. One with a picture is opened as layers too, and a QR
  code in it stays one: what it says can be changed.
- `edit.find` and `edit.replace` find words on every page and put others there, in one step for all.
- A new design begins with one question. Say in a sentence what you are making and pick one of four finished designs, or
  take a ready poster, logo, post, cover, invitation or business card and change its words. AI needs a host with a
  model; without one the ready designs come first.
- The side panel has what most people come for: AI (another design, a change to this page, a picture drawn for it),
  designs, style, text, elements, pictures and layers. Style changes the arrangement or the colors at a press and keeps
  the words. Each is one step to undo, and a page you worked on is never written over.
- A chosen text can be said in other words: shorter, livelier or translated, with three to pick from.
- A press chooses the words themselves and a drag moves only them, also inside a layout. What fills a row or column
  keeps its size when it is taken out.
- Scrolling stops at the pages, and scrollbars show when there is more than the view.
- A `.kdesign` file of the earlier Kition Design, which is Kition Mockup now, is refused with a word on where it opens,
  instead of opening empty.
- The editor: pages beside each other on a canvas, layers moved, sized and turned by hand, words written on the
  page, panels for layers, looks and the brand, and a page made in several sizes at once.
