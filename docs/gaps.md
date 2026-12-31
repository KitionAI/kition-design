# Gaps

Every known shortfall of Kition Design. The order of work is in [roadmap.md](roadmap.md).

## Not there yet

- **Comments and live co-editing.** The engine merges drafts and follows copies; the editor does not co-edit.
- **Importing PSD and PPTX as layers.** Save them as PDF or PNG: those come in as pictures.
- **Print.** No bleed, no crop marks, no CMYK. A PDF has the page's own size.
- **Animation and video.** A design is still.
- **A library of photos and drawings.** The kit has shapes, icons and marks, and takes any picture you have.

## Differences on what works

- **Other sizes.** A band can end early and a wide page can leave one side empty even with no warning.
  The [size comparison](../web/tests/measure/README.md) measures these separately from the editor's checks.
- **How good a design is that an agent makes from a sentence** depends on its model, and is not measured.
- **Fonts:** the kit comes with no Chinese serif and no very heavy Chinese sans serif. A weight a font does not
  have is taken from the nearest one.
- **A logo is a mark and a name in letters of the kit's fonts.** Letters cannot be drawn anew.
- **A composed page keeps to its arrangement:** long words get smaller letters, and a part it has no place for is
  left out, which the answer names. There are 26 arrangements and 12 looks.
- **Not every script has a font.** The kit's fonts have Latin, Greek, Cyrillic, Chinese, Japanese and Korean. For
  Arabic, Hebrew, Thai, the scripts of India, Georgian, Armenian and all others a text needs a font that is installed
  on the computer; without one each letter is an empty box. `design_check` names those letters.
- **Emoji are not drawn:** each is an empty box, which `design_check` tells. A few signs, such as ♥, ★ and ✓, are
  letters of the kit's fonts and are drawn in the color of their text.
- **A line has no arrowheads.** The arrow is a shape.
- **A pattern as a fill is drawn as its background color**, and a picture as a fill is refused: use a picture
  with the outline of the shape.
- **Another size is an arrangement, not a new design:** `page.adapt` places and scales what is there. It does not
  shorten words, leaves out only what it is told to (`ids`), and a very different shape needs a look.
- **What was set on another size stays its own:** the editor cannot make a field follow the first page again
  except by undo.
- **A page of a PDF or an AI file is one picture:** its words and shapes cannot be changed.
- **An imported SVG is not always layers.** What has a mask, a filter or a pattern becomes a picture of itself. Words
  on a path, and words with an outline or a line under them, become shapes. Over 5,000 layers the whole drawing is
  one picture. A picture the SVG only names is left out.
- **An `.svg` file holds what an SVG can say.** Its layers have no brand color, text style, layout or lock in another
  program, and on another computer they have none here either: save the design as `.kdesign` to pass those on. Another
  program sees a QR code as the shapes it is drawn with, and so does Design one that is filled with a gradient.
- **Only `.kdesign` and `.svg` files are opened themselves.** A PDF, a PSD, a presentation or a photo would lose
  something when it is written back, so it is brought into a design and the file stays as it is.
- **Layers are copied and not cut.** Copied layers can be pasted in the same design; in another design their
  words are pasted as a text.
- **A text is selected letter by letter in the order it is stored:** in a line that mixes writing directions the
  selection is drawn as one box.
- **The canvas is worked with a mouse or a trackpad:** two fingers on a touch screen do not zoom.
- **A picture is cut with numbers,** not by dragging its edges in the box.
- **A QR code is not read back:** scan the exported picture before it is printed.
