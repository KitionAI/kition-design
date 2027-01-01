# Architecture of Kition Design

A design is a KDM state; a command is one transaction of it; the page's editor and an agent's
headless process run the same engine. This page says what is particular to Design. What every kit
shares is in the [Kition Base's architecture](https://github.com/KitionPkg/kition-base/blob/main/docs/architecture/README.md).

## Layers

| Crate | Owns | Depends on |
|---|---|---|
| `crates/formats/kdesign` | The `.kdesign` container's parameters | kition-base |
| `crates/kdm/kdm-model` | The schema, the view of a design, repair, the file as a KDM state | `kdesign` |
| `crates/render/text` | Words as lines of glyphs: fonts, breaking, spacing, where each letter is | kition-base's font book |
| `crates/render/scene` | Where every layer lies, and each as SVG | `kdm-model`, `text` |
| `crates/engine/model` | The commands, other sizes, what is read | `scene` |
| `crates/engine/check` | `design_check`: what is wrong with a design | `scene` |
| `crates/engine/import` | Other files as layers: SVG, PDF, pictures | `scene`, `model` |
| `bindings/wasm` | `DesignDocument`: the engine of the page and of the process, pictures, exports | all of the above |
| `bindings/headless` | The `kition-design` executable | `bindings/wasm` |
| `web/` | The editor, on `@kition/base/editor` | the engine as WebAssembly |

## The design

A design has pages, brand colors and text styles. A page has a size, what is behind its layers, and layers
from back to front. A layer is a frame, a group, a shape, a text, a picture or a QR code; the first two hold
layers.

- **Everything a person can point at is an object with an id**: pages, layers, brand colors, text styles.
- **A length is a point of the page**, a pixel of a picture exported at its own size. A box is `x`, `y`,
  `width` and `height` in what the layer lies in, and a turn about its middle.
- **The words of a text are one field**, and the parts that look otherwise are ranges of its characters.
- **A picture names its file and does not hold it** (`kdm.AssetRef`, the SHA-256 of the bytes).
- **A look is looked up in one order**: what the layer says itself, its text style, the layer it follows on
  another size, then the default. A brand color is named, not copied, so it changes everywhere at once.

## One picture, drawn once

Every layer becomes SVG with its words as outlines (`crates/render/scene`). The editor puts that SVG on the
page, `file.render` and the PNG and JPEG exports rasterize it, and the SVG and PDF exports write it. So what a
person sees, what an agent looks at and what is exported have the same line breaks and the same letters, and
no font of the machine changes them.

Each layer's SVG has a print. The editor sends the prints it has and is given only the layers that look
different (`pageView`), so a drag redraws what it moves. The same answer names the rows and columns of which
nothing is seen (`plain`): a press goes through those to the words in them.

Words are laid out by the kit: bidirectional order, line breaks by Unicode's rules with those of Chinese and
Japanese, shaping, and one letter after another from the font book. `textLines` tells the editor where each
letter came to lie, for its caret and selection.

## Layout

A frame without a `layout` leaves its layers where their boxes say. One with a layout puts them in a row or a
column: each side of a layer is fixed, as large as what is in it (`hug`), or takes the room that is left
(`fill`). Sizes are found from the inside out, then room is given from the outside in. A width that changes
breaks a text anew and so changes its height, which is why widths are settled first. A layer that filled its
row or column keeps the size it is seen in when it leaves.

## Other sizes

`page.adapt` makes a page of another size. It copies the layers with their boxes only: every other field stays
empty and is read from the layer it follows (`source`). A change of the first page is seen on every size, and a
field that is set on the new page stops following. `sourceScale` says how many times as large the letters, lines,
corners and gaps are.

The arrangement is found in steps. What fills the page fills the new one, and what goes across it goes across.
A picture or an area of color that goes across with nothing on it gets thicker or thinner, so that the rest has
to change less. What lies together moves together; each block keeps its margin at the edge it was nearest to, and
what an edge cut off is cut off again. A circle stays round, also when it is as wide as the page; one of color
that opposite edges cut off is the ground and goes across like a band. For a continuous row of painted
rectangles across a page or a manually placed frame, the vertical positions and heights come from the block. The
left and right edges follow the width of the parent. Outlines and paths that fill a tile follow its box. Smaller
figures keep their proportions about its centre. Rows that touch are adjusted together. A gap, a hidden tile, a
figure crossing a join, another piece of the pattern above or below the rows or a layer that has come to stand
beside them prevents this adjustment.
Blocks that would lie on each other are pushed apart, and get smaller when
there is no room. Layers that `ids` does not name are hidden on the new page, and their room is closed.

On a wide cover, a vertical list can sit beside a heading with a sign-up code and notes below it.
The list must fit and the heading must still lead. A title in an empty corner of a cropped ellipse can
move separately. The placement pass checks the curve again at the new size and keeps a figure that was
inside the page in view.

`needsReview` asks a person or an agent to look. An arrangement can already ask for this during placement.
After both hand-built and composed pages follow their sources, the kit also checks the resulting page
for small, cut or covered words, margins, changes of heading, a short solid band and small QR modules.
It estimates text size on a phone 360 pixels wide, at half size for landscape pages and in points for the
842 × 1191 poster. These estimates do not check every loss of contrast, balance or QR readability.

The [size comparison](../web/tests/measure/README.md) is a separate test tool. It compares source and
adapted layers and samples the rendered pages. It records `needsReview` alongside its findings so a false
negative in the engine stays visible.

## Commands

`crates/engine/model/src/catalogue.rs` declares them with their parameters. Every write is one transaction: it
happens or it does not. What a command does not know is refused by name. `edit.steps` runs several as one step to
undo. `layer.set` works on any number of layers of any kind; what only one kind has is set by the command of that
kind.

A write states what it rests on (`premises.rs`): the objects it names and the fields it reads. When another
person or the agent changed one of those, it is refused as a conflict that names it.

## Checking the page

The check works from the placed layers. It compares the area taken up on the two sides of the page, counting
lines of words where they are drawn and clipping them to their frames. On another size it also checks whether
adjoining strips of color still reach both edges. The frame alone can stretch while its contents stop short.
Both findings use `design.empty-area`. For `design.low-contrast`, a check inside each letter catches a lost
character even when the rest of the line reads well. It skips spaces and uses each run's own color.

## The editor

`web/src` keeps no copy of the design. It reads the engine's `file.inspect` after each change, and `layer.get`
for what is chosen.

| Folder | What |
|---|---|
| `design/` | The design as it is read, its pages as they are drawn, parts of a text |
| `canvas/` | The pages, what the hand does on them, words written in place |
| `make/` | From words to a finished page: which designs are offered |
| `panels/` | The start, the side panel (designs, style, text, elements, pictures, layers), looks, the brand, pages and sizes |
| `pictures/` | The files of pictures, between the engine and the host |
| `view/` | What is shown and chosen, and what is done with it |

- **A value under the hand is one step.** A drag or a slider runs a command for each value; each takes the place
  of the one before (`replaces`), so the page shows the real result, one undo takes all of it back, and Escape
  leaves the design as it was.
- **A drag is worked out from where it began**, never from its last value, so what rounding does never adds up.
- **Words are written on the page.** The engine draws them. A field that is not seen takes the keys and what an
  input method composes, and lies at the caret so that its window opens there.
- **A press means the words.** In a row or column that is not seen it chooses the text itself, and a drag moves
  only that. In one that is seen a drag changes the order, and out of it the layer lies free on the page.
- **The pages stay in sight.** Scrolling stops at them, and scrollbars show when there is more than the view.

### From words to a page

What a design says, how it is arranged and how it looks are kept apart. `page.compose` takes the words by their part
(heading, line under it, date, place, button), the name of an arrangement and that of a look, and makes a page of
any size of them. The panel and an agent call the same command, so both get the same page.

`crates/engine/model/src/compose` works out the commands that draw the page, and the document runs them as one step
to undo: what comes is layers and brand colors like any others. `crates/engine/model/data` lists the arrangements,
looks and marks with what each is good for; `arrangement.list` tells an agent, and the editor reads the same files.
A title is as large as its room lets it be. It breaks between words, which Chinese has a dictionary for. Typed longer,
it goes on in the next line; `text.set` with `fit` sets other words, or larger letters, in the room the text has.

- **Every card is a real page.** A second engine that nobody sees composes each one, so what is picked is what
  comes. A card drawn before its font was there is drawn again.
- **AI is the agent's.** The editor asks no model itself, so there is one place to ask. An agent writes the words and
  picks an arrangement and a look by name. It places nothing, so what it makes has margins, sizes and contrast that
  hold, and `arrangement.list` tells it how much each has room for.
- **Nobody's work is written over.** A design takes the place of the page only while the page is empty or as it was
  put there, its size too. Otherwise it goes on a new page. The engine sees to it (`compose/left.rs`), so it holds for
  a person and an agent alike. Another arrangement of a page takes away only layers it knows to have made,
  by their ids: what was added stays, a group or a frame also when nothing is left in it, and so do pages of other
  sizes that were worked on. The ids are kept while the design is open and are not in the file: when it is opened again
  every page counts as a person's, and another arrangement goes on a new page. An SVG has one page: there a person is
  asked first, about the page as it is then, and an agent is refused.
- **A page of another size follows the first in every word.** Where an arrangement sets the title in other parts on that
  size, the layers of the first page are placed there instead. A text that has words of its own is told by the check.
- **Other colors keep the words readable:** the five brand colors change, and each is made darker or lighter until
  what stands on it has contrast.

## Files

A `.kdesign` file is kition-base's container with the KDM state and the pictures. One of the earlier Kition Design,
which is Kition Mockup now, is refused and named as such, so it is never seen empty and saved over. PNG, JPEG, WebP and GIF files can
be put on a page. A picture is read once when it is added, with limits on its size, and one that is damaged is
refused. Exports are PNG, JPEG, SVG and PDF, with a page of the design for each page of a PDF.

An SVG is also opened itself (`crates/engine/import/src/native`). Its text is kept, and each layer knows the element
it was read from. A save is always worked out from the text that was opened and the design as it is now: an element
that lies elsewhere gets a `transform`, one of another color a `style`, one whose layer is something else is written
anew, and all other characters stay. So what a design has nothing like is still there, and nobody's change is
written twice. Nothing of the kit goes into the file. What an SVG does not say of a layer (that it is locked, which
brand color it has) is in the state the host keeps; when the file is read again, the file is right about all it says,
and a layer it still has keeps the rest.

`file.import` reads another file into a tree of layers first and then writes that in one transaction, so a drawing
of thousands of shapes is one step to undo, or nothing at all. An SVG comes apart: outlines are shapes, lines of
words are texts, a clip is a crop or a frame that cuts. What a design has nothing like (a mask, a filter, a
pattern) is drawn as it looks and put in its place as a picture, and the answer names those layers. Words that
follow a path or are set letter by letter come as their outlines. A page of a PDF is one picture on a page of its
size. A file never makes the kit read another: a picture it only names is counted as missing.
