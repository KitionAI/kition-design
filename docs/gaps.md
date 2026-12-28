# Gaps

Every known shortfall of Kition Visual. The order of work is in [roadmap.md](roadmap.md).

## Not there yet

- **Comments and live co-editing.** The engine merges drafts and follows copies; the editor does not co-edit.
- **Opening other design files.** A design begins empty or from a `.kvisual` file. Only pictures are brought in.
- **Print.** No bleed, no crop marks, no CMYK. A PDF has the page's own size.
- **Animation and video.** A design is still.

## Differences on what works

- **Fonts:** the kit comes with no Chinese serif and no very heavy Chinese sans serif. A weight a font does not
  have is taken from the nearest one.
- **Emoji are not drawn in color.**
- **A line has no arrowheads.** The arrow is a shape.
- **A pattern as a fill is drawn as its background color**, and a picture as a fill is refused: use a picture
  with the outline of the shape.
- **Another size is an arrangement, not a new design:** `page.adapt` places and scales what is there. It does not
  shorten words, leaves out only what it is told to (`ids`), and a very different shape needs a look.
- **What was set on another size stays its own:** the editor cannot make a field follow the first page again
  except by undo.
- **Layers are copied and not cut.** Copied layers can be pasted in the same design; in another design their
  words are pasted as a text.
- **A text is selected letter by letter in the order it is stored:** in a line that mixes writing directions the
  selection is drawn as one box.
- **The canvas is worked with a mouse or a trackpad:** two fingers on a touch screen do not zoom.
- **A picture is cut with numbers,** not by dragging its edges in the box.
- **A QR code is not read back:** scan the exported picture before it is printed.
