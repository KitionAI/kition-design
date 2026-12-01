# Changelog

## Unreleased

- One export command, `file.export`: `format` (png, jpg, webp, svg, pdf, xml, fig) is required
  unless a path's extension or the layers' export settings name it; `pages` exports frames by
  number, `perObject` writes one file per layer (with `exportSettings` or `assets`, by each layer's
  export settings), `quality` (jpg) and `background` (png, jpg, webp) are new, and a parameter that
  does not apply to the chosen format is refused. `file.exportSvg`, `file.exportFramesPdf` and
  `file.exportLayers` are gone. `kit.json` lists every format `file.export` writes.
- Comment commands: `comment.goto` replaces `comment.open` and `comment.zoom` (`ids`),
  `comment.previous` replaces `comment.next`'s `dir`, `comment.add` without `body` opens a new
  comment in the editor, and the parameters are `body` (was `text`) and `comment` (was `reply`).

## 0.1.0

First public version.
