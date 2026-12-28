# Changelog

Changes to Kition Design, newest first. A version is the `version` in `kit.json`.

## Unreleased

- The kit: designs (`.kdesign`) of pages with texts, shapes, pictures, QR codes, frames that lay out their
  layers, and groups; brand colors and text styles; `design_check`; pictures of a page or a layer; PNG, JPEG,
  SVG and PDF; the headless executable.
- `page.adapt` makes the same design in another size. What is on it follows the first page until it is set there.
  With `ids` only some layers go along.
- `file.import` brings in other files. An SVG becomes shapes, texts and pictures that can be changed; each page of a
  PDF, or of an AI file saved with its PDF, a picture on a page of its size. In the editor: File ▸ Import…, or drop the
  file on a page.
- An `.svg` file is opened itself and saved as an SVG: only the elements that changed are written, nothing of the kit
  goes into the file, and one nobody changed is the same bytes.
- `edit.find` and `edit.replace` find words on every page and put others there, in one step for all.
- The editor: pages beside each other on a canvas, layers moved, sized and turned by hand, words written on the
  page, panels for layers, looks and the brand, and a page made in several sizes at once.
