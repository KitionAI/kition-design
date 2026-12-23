# The design file format

What a Kition Design file holds. The sections outside the generated part are written by hand; see
kition-sdk's `docs/platform/kit-format-page.md` for what each holds, and
`docs/platform/data-architecture.md` for the layers they build on.

## The file and its entries

Kition Design edits one kind of file, **`.kdesign`**, its own design file (`kit.json`'s format
`design`), media type `application/vnd.kition.design+zip`. It is the Kition document file of
`KitModel` M25 to M27, read and written by kition-sdk's `kition-container`
(`crates/formats/format/src/container.rs` holds this format's parameters). A ZIP whose entries are,
in this order:

| Entry | Compression | Content |
| --- | --- | --- |
| `mimetype` | stored, first, no extra field | `application/vnd.kition.design+zip` |
| `meta.json` | DEFLATE | `format` (`kition.design`), `formatVersion` (1), `kit` (`kit.design`), `kdm` (1), `schemaVersion` (the document's minimum schema version), `docId` |
| `content.json` | DEFLATE, level 6 | the design's content in the KDM content encoding: the objects below, their state and nothing else |
| `library/manifest.json` | DEFLATE | only in a file published as a library: the library's id, name, version, description, the time it was published (Unix seconds) and what it offers (components, styles, variable collections and variables, each by id, name, version and whether it is offered) |
| `library/content.json` | DEFLATE | only in a file published as a library: the published snapshot, KDM content of its own in the same encoding and with the same schema as `content.json`; a file that uses the library reads only these two entries |

Every entry carries the ZIP's fixed date, so the same content is the same entries. The file holds
no history, no view of the design (the page shown, the zoom, the selection), no thumbnail and no
image bytes: an image is an `Image` object whose `asset` is an asset reference
(`{"asset": "kition-asset:<sha256>", "mime": "image/png", "size": …}`, `KitModel` M30) with the
bitmap's `pixelWidth` and `pixelHeight` in pixels, and the host keeps the bytes. A file written where no
host does (by the headless kit) is a package: it carries a copy of each image it names as
`assets/<sha256>`, which counts only while its bytes hash to that name, and it is saved as a package
again. Any other entry with a safe name is kept byte for byte and written back after these.

A reader refuses a file, opening nothing, with one of three codes: `not-a-design` (no stored
`mimetype` first entry naming the design's media type, or a `meta.json` that names another
format), `newer-version` (a newer `formatVersion`, or a minimum schema version newer than the
kit's) and `damaged` (a missing entry, an unsafe or repeated entry name, encryption, ZIP64, a size
or count over the limits, a `meta.json` whose `docId` is not the content's, a
`content.json` with a `version`, which is a host's snapshot, or an entry of the earlier layout:
`kdm/`, `images/`, `library/images/`, `library/document.json`).

`.fig` and `.sketch` files are opened by import (`kit.json`'s format `design-import`, role `view`):
they are read into a new design, never written back in place.

## The kit's own value types

The design has no shared types: every value is the kit's own, described under "Definitions"
below. Every member is lower camel case and every word value lower camel case (`KitModel` M28); a
value that is one of several shapes names its shape by `kind`; a member that is not set is left out.
An object id is a KDM id; a layer, style, variable, collection, mode or image is named inside a
value by its `key` (the id the kit's tools and commands use), so a reference means the same layer on
every KDM state.

**Layers.** Every layer of every page is a `Node` object named by one node of the `Design.nodes`
tree (pages are its roots, children follow their parent in order); the copies of library
components are the nodes of `Design.libraryStore`. A layer's values are split by what is edited
together, so two people editing different values of one layer both keep their change: `kind`
(what it is, with what that kind holds), `frame` (where it is and its size), `stroke`, `corners`,
`layout`, `childLayout`, `constraints`, `prototype`, `bindings`, `instance`, `dev` and `props`
(the rest). A frame at (40, 40), 320 × 200:

```json
"kind": { "kind": "frame" },
"frame": { "transform": { "a": 1, "b": 0, "c": 0, "d": 1, "e": 40, "f": 40 }, "width": 320, "height": 200 }
```

**Paints and effects** are objects of their own, one per entry of the layer's `fills`, `strokes`
and `effects` lists, so a paint keeps its place and its bindings when two people reorder, add or
remove paints at once. A gradient fill whose second stop is bound to the variable `accent`:

```json
{ "$type": "Paint",
  "paint": { "kind": "gradient", "shape": "linear", "from": { "x": 0, "y": 0.5 }, "to": { "x": 1, "y": 0.5 }, "width": { "x": 0, "y": 1 },
             "stops": [{ "position": 0, "color": { "rgb": "#000000" } },
                       { "position": 1, "color": { "rgb": "#FFFFFF" } }],
             "opacity": 1, "blend": "normal" },
  "bound": { "stops/1/color": "accent" } }
```

**Text.** A text layer's `kind` holds its box (the base style, alignment, auto resize, list
spacing, text on a path) and its `text` field the characters plus one final line break, each
character carrying every field of its style as a mark (`fontFamily`, `fontSize`, `lineHeight`,
`fills`, …) and each paragraph's break its list settings (`list`, when they are not the plain
ones):

```json
[{ "insert": "Hello", "attributes": { "fontFamily": "Inter", "fontStyle": "Bold", "fontSize": 12, "lineHeight": { "kind": "auto" },
                                      "letterSpacing": { "kind": "ratio", "ratio": 0 }, "decoration": "none", "case": "original" } },
 { "insert": "\n", "attributes": { "list": { "list": "numbered", "indent": 0 } } }]
```

**Styles and variables.** A `Style` holds what it sets in `value` (`{"kind": "paint", "paints": […]}`,
`text`, `effect`, `grid`); a `Variable` its value in each mode in the `values` map, keyed by mode
id (`{"kind": "color", "color": {…}}`, `number`, `string`, `boolean`, or `{"kind": "alias",
"variable": "<key>"}`); a `Collection` its modes as `Mode` objects.

**Prototype.** A layer's interactions are in `prototype.interactions`: a trigger, actions, a
transition, a duration and an easing, each told apart by `kind`
(`{"trigger": {"kind": "onClick"}, "actions": [{"kind": "navigate", "dest": 12}], "transition":
{"kind": "dissolve"}, "duration": 300, "easing": {"kind": "easeOut"}}`); a page's flows and
device are in its `kind`.

**Comments.** A thread is a `CommentThread` object and each of its messages a `Comment` object
(`KitModel` M23), free-standing beside the layers. The thread's `anchor` is the shared
`kdm.CommentAnchor` and holds only its keys: the layer it is on (`ids`, the layer's object id, or
the page's for a thread on the page itself), its page (`page`, the page's `key` as a string) and
the pin (`point`, in the anchored layer's space, else the page's). The thread's id in the engine is
its `key`. When the layer a thread is anchored to has no object in the content, `ids` names the
page and the thread's `props.node` keeps the layer's `key`. Who has read a thread is each person's
own and is not stored.

**Document settings** are one entry each of `Design.settings` (the file's name, its kind, document
colours, colour profile, image presets, annotation categories, a board's timer and vote, the
library store's root), and each voter's ballot is an entry of its own, `votes/<voter>`, so people
voting at once all count. **Libraries** the design uses are `Library` objects (`path`: the library
file as the workspace names it), and the record of each copy taken from one a `LibraryCopy` object
(`kind` `component`, `style`, `collection` or `variable`, `local` the copy's id, `record` the
copy's record).

## Units

- **Lengths and positions are pixels**, the canvas's own unit: a design has no physical size until
  it is exported (a frame's `width`, a stroke's `weight`, a gap, a padding, a corner radius, a blur
  radius, a font size, the `e` and `f` of a transform). An `Image`'s `pixelWidth` and `pixelHeight` are
  the bitmap's pixels. A PDF export's `bleed` is pixels too, one point per pixel in the PDF.
- **Angles are degrees**, clockwise (a glass effect's `lightAngle`; an image paint's `rotation`,
  a multiple of 90; an ellipse's arc `start` and `sweep`, 360 being the whole ellipse, written as
  the shortest decimal that reads back as the arc the design holds, so that a file saved again
  holds the same number).
- **Ratios are fractions**, 1 being 100%: opacity, a colour's `alpha` and `rgbFloat` channels, gradient stop positions
  and handles (in the layer's unit box), image adjustments (-1 to 1), a star's `innerRatio`, an
  arc's `inner`, corner smoothing, a tile or export scale, a width profile's positions and scales,
  and a line height, letter spacing, decoration thickness or offset given as a share of the font
  size (`{"kind": "ratio", "ratio": 1.5}`: 150%, kept to 15 significant digits).
- **Durations and delays are whole milliseconds** (`duration`, `delay`, an `afterDelay`
  trigger's `delay`, a paused timer's `left`); **dates are ISO 8601 UTC** (a comment's `created` and `edited`, a
  running timer's `ends`, with milliseconds).
- The kit's other values: a grid track's `value` is pixels when it is fixed and a share of the free
  space when it fills; a brush's `spacing` and `scatter` and a stroke's `miterLimit` are multiples
  of the stroke weight; a variable font axis value is in the axis's own units; an easing spring's
  `mass`, `stiffness` and `damping` and a bezier's control points are unitless.

The stored form follows `KitModel` M29: a `Comment`'s `created` and `edited` are ISO 8601 dates, each
left out when unknown.

## Kept members

The design keeps no member for another file format: a `.fig` or `.sketch` file is read into the
model and nothing of it is kept to write back. The one value the kit keeps without giving it a
meaning is `Node.props.pluginData`, free-form text plugins and agents set on a layer, kept as
written.

## What can be linked to

The design stores no link to another file in a value (`kdm.Link`): its images are asset references
and its libraries `Library` objects. A link to a `.kdesign` names its place with the `view` members
the kit's views take (`file.render`'s `target`): `id` (a page's id, `page:<n>`, or a layer's,
`shape:<n>`), or a check's target as `design_check` gives it, `part` (the page's id) with `objectId`
(the layer's id), and `area` (`{x, y, width, height}` in page coordinates, on the page named).
Every id is stable for the layer's lifetime and the same on every KDM state.

## Round trip

**`.kdesign`.** Everything above, as the content the generated part describes; a `.kdesign` saved
unchanged holds the same entries.

**`.fig` and `.sketch`** are imported, best effort, into a new design: what the model holds of
them is read and nothing else is kept, so a design is never written back to the file it came
from. Export (`file.export`) writes `.fig`, PNG, JPG, WebP, SVG, PDF and Android Vector Drawable
(`.xml`).

<!-- kition-format:begin (generated by kition-sdk tools/format-page.mjs from the schema; edit the schema, not this text) -->

## Object types

Generated from the kit's `model/schema.json` (`kit.design`, schema version 1). The root type is `Design`. A field left out of an object is empty (KitModel M5); a value's kinds are KitModel's field kinds, and a described value has the shape given here (KitModel M31).

### `Design`

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `collections` | list | `Collection` |  |
| `images` | list | `Image` |  |
| `libraries` | list | `Library` |  |
| `libraryCopies` | list | `LibraryCopy` |  |
| `libraryStore` | tree | `Node` |  |
| `nodes` | tree | `Node` |  |
| `settings` | map | entries `name`, `kind`, `documentColors`, `libraries`, `colorProfile`, `imagePresets`, `annotationCategories`, `timer` and 2 more; entries `votes/…` | The document's own values, one key each. |
| `styles` | list | `Style` |  |
| `variables` | list | `Variable` |  |

`Design.settings` entries:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `name` | string |  | required | The file's name. |
| `kind` | one of `design`, `board` |  |  | What the file is for (left out: `design`). |
| `documentColors` | array of [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor) |  | required | The colours saved in "Document colors". |
| `libraries` | [`LibrariesSetting`](#librariessetting) |  |  | Where the library store is: `store`, its root's key (the links and the copies' records are objects of their own). |
| `colorProfile` | one of `srgb`, `displayP3` |  | `"srgb"` | The colour space colour values are in. |
| `imagePresets` | array of [`ImagePreset`](#imagepreset) |  |  | Image adjustment presets saved in the file. |
| `annotationCategories` | array of [`AnnotationCategory`](#annotationcategory) |  |  | The annotation categories (left out: the four the file starts with). |
| `timer` | [`BoardTimer`](#boardtimer) |  |  | A board's countdown. |
| `vote` | [`Vote`](#vote) |  |  | A board's vote, running or ended. |
| `libraryStore` | [`NodeRegisters`](#noderegisters) |  |  | The library store root's registers. |
| `votes/…` | array of integer |  | required | A voter's ballot (`votes/<voter>`): the objects they put their votes on. |

### `Collection`

tool id `` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `key` | string |  | read-only |
| `modes` | list | `Mode` |  |
| `name` | string |  | optional |
| `props` | json | members `extends` | optional |

`Collection.props` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `extends` | string |  |  | An extended collection: the collection it extends (a library copy). |

### `Comment`

tool id `comment:` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `author` | string |  |  |
| `body` | text | plain text |  |
| `created` | string |  | optional, When it was written, ISO 8601 UTC (left out: unknown). |
| `edited` | string |  | optional, When its text was last edited, ISO 8601 UTC (left out: never). |
| `key` | integer |  | optional, read-only |
| `mentions` | json | [`kdm.CommentMentions`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcommentmentions) | optional, The people the comment's text mentions, each where its body says `@` and their name; left out: none. |
| `name` | string |  | optional |
| `reactions` | json | array of [`Reaction`](#reaction) | optional, Emoji reactions and who left them. |

### `CommentThread`

tool id `thread:` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `anchor` | json | [`kdm.CommentAnchor`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcommentanchor) |  |
| `comments` | list | `Comment` |  |
| `key` | integer |  | optional, read-only, The thread's id (the engine's comment id); a thread without one is not read. |
| `props` | json | members `node` | optional, What the shared anchor cannot name: the anchor layer, when `ids` names the page because the layer has no object. |
| `resolved` | boolean |  | optional, "resolved" |

`CommentThread.props` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `node` | integer |  | required | The anchor layer's `key`, when the content holds no object for it. |

### `Effect`

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `bound` | map | entries `*` | Variables bound to fields of the value, by the field's path inside it (`color`, `stops/1/color`, `radius`). |
| `effect` | json | [`EffectValue`](#effectvalue) | The effect. |

`Effect.bound` entries:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required | The variable's `key`. |

### `Image`

tool id `` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `asset` | blob | [`kdm.AssetRef`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmassetref) | optional |
| `key` | string |  | read-only |
| `pixelHeight` | integer | pixels | optional, The bitmap's height in pixels. |
| `pixelWidth` | integer | pixels | optional, The bitmap's width in pixels. |

### `Library`

tool id `` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `key` | string |  | read-only |
| `name` | string |  | optional |
| `path` | string |  | optional, The library file, as the workspace names it. |
| `version` | integer |  | optional, ≥ 0, The library version the design last took. |

### `LibraryCopy`

read-only (kept as read).

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `kind` | string |  | `component`, `style`, `collection` or `variable`. |
| `local` | string |  | The copy's id: a component copy's root layer, else the local style, collection or variable. |
| `record` | json | [`LibraryRecord`](#libraryrecord) | The copy's record. |

### `Mode`

tool id `` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `key` | string |  | read-only |
| `name` | string |  | optional |

### `Node`

tool id `` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `bindings` | json | [`Bindings`](#bindings) | optional, Its links to styles and variables. |
| `childLayout` | json | [`ChildLayout`](#childlayout) | optional, How it sizes itself in an auto layout parent. |
| `constraints` | json | [`Constraints`](#constraints) | optional, How it follows its parent's resizing. |
| `corners` | json | [`Corners`](#corners) | optional |
| `dev` | json | [`Dev`](#dev) | optional, Handoff. |
| `effects` | list | `Effect` |  |
| `fills` | list | `Paint` |  |
| `frame` | json | [`Frame`](#frame) | optional, position, Where the layer is and its size. |
| `hidden` | boolean |  | optional, "hidden" |
| `instance` | json | [`InstanceOverrides`](#instanceoverrides) | optional, Instances and component properties. |
| `key` | string |  | optional, read-only, The layer's id, the one every tool answers and takes: `page:<n>` for a page, `shape:<n>` for every other layer. |
| `kind` | json | [`NodeKind`](#nodekind) | What the layer is, and what that kind of layer holds. |
| `layout` | json | [`AutoLayout`](#autolayout) | optional, A frame's auto layout. |
| `locked` | boolean |  | optional, "locked" |
| `mirrors` | integer |  | optional, Inside an instance: the main component's layer this one mirrors (its `key`). |
| `name` | string |  | optional |
| `opacity` | number | fraction | optional, ≥ 0, ≤ 1 |
| `props` | json | [`NodeProps`](#nodeprops) | optional, Its other values. |
| `prototype` | json | [`Prototype`](#prototype) | optional, Its prototype interactions and scrolling. |
| `stroke` | json | [`StrokeProps`](#strokeprops) | optional, The stroke geometry its stroke paints share. |
| `strokes` | list | `Paint` |  |
| `text` | text | rich text (marks below) | A text layer's characters and a final line break, each character's style as marks. |

`Node.text` marks:

| Mark | Grows | Value | Unit |
| --- | --- | --- | --- |
| `case` | after | one of `original`, `upper`, `lower`, `title`, `smallCaps` |  |
| `decoration` | after | one of `none`, `underline`, `strikethrough` |  |
| `decorationLook` | after | [`DecorationLook`](#decorationlook) |  |
| `fills` | after | array of [`PaintValue`](#paintvalue) |  |
| `fontFamily` | after | string |  |
| `fontSize` | after | number | pixels |
| `fontStyle` | after | string |  |
| `letterSpacing` | after | [`LetterSpacing`](#letterspacing) |  |
| `lineHeight` | after | [`LineHeight`](#lineheight) |  |
| `link` | after | string |  |
| `list` | none | [`ParaList`](#paralist) |  |
| `styleId` | after | string |  |
| `variations` | after | object of number |  |

### `Paint`

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `bound` | map | entries `*` | Variables bound to fields of the value, by the field's path inside it (`color`, `stops/1/color`, `radius`). |
| `paint` | json | [`PaintValue`](#paintvalue) | The paint. |

`Paint.bound` entries:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required | The variable's `key`. |

### `Style`

tool id `` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `key` | string |  | read-only |
| `name` | string |  | optional |
| `props` | json | members `description`, `bound` | optional |
| `value` | json | [`StyleValue`](#stylevalue) | What the style sets. |

`Style.props` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `description` | string |  | `""` |  |
| `bound` | object of string |  |  | Variables bound to fields of the value, by the keys a layer's bindings use (`fills/0/color`, `fontSize`). |

`Style.props.bound` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required | The variable's `key`. |

### `Variable`

tool id `` + `key`.

| Field | Kind | Value | Notes |
| --- | --- | --- | --- |
| `collection` | string |  | optional |
| `key` | string |  | read-only |
| `name` | string |  | optional |
| `props` | json | members `description`, `scopes`, `hiddenFromPublishing`, `extends`, `overrides`, `codeSyntax` | optional |
| `resolvedType` | string |  | optional |
| `values` | map | entries `*` | The value in each mode, by mode id. |

`Variable.props` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `description` | string |  |  |  |
| `scopes` | array of string |  |  | The properties pickers offer the variable for (left out: every one; empty: none). |
| `hiddenFromPublishing` | boolean |  |  |  |
| `extends` | string |  |  | In an extended collection: the variable it inherits from. |
| `overrides` | array of string |  |  | The modes whose value it overrides. |
| `codeSyntax` | object of string |  |  | The name code uses for it, by platform (`WEB`, `iOS`, `ANDROID`). |

`Variable.props.codeSyntax` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required |  |

`Variable.values` entries:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | [`VariableValue`](#variablevalue) |  | required |  |

## Definitions

The value shapes the schema defines once and names by `type` (KitModel M31):

### `Action`

What an interaction does, told apart by `kind`.

Value: object tagged by `kind`: `navigate`, `back`, `scrollTo`, `openOverlay`, `swapOverlay`, `closeOverlay`, `openUrl`, `changeTo`, `setVariable`, `setVariableMode`, `conditional`.

Told apart by `kind`:

- `navigate`: `dest`: integer; `preserveScroll`: boolean (optional)
- `back`: no further members
- `scrollTo`: `dest`: integer; `offset`: [`Vec2`](#vec2) (optional)
- `openOverlay`: `dest`: integer; `position`: one of `center`, `topLeft`, `topCenter`, `topRight`, `bottomLeft`, `bottomCenter`, `bottomRight`, `manual`; `closeOnOutside`: boolean; `background`: [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor) (optional); `offset`: [`Vec2`](#vec2) (optional); `anchor`: one of `screen`, `triggerInside`, `triggerOutside` (optional)
- `swapOverlay`: `dest`: integer
- `closeOverlay`: no further members
- `openUrl`: `url`: string
- `changeTo`: `dest`: integer
- `setVariable`: `variable`: string; `value`:  (optional); `expr`: [`Expr`](#expr) (optional)
- `setVariableMode`: `collection`: string; `mode`: string
- `conditional`: `blocks`: array of [`ConditionalBlock`](#conditionalblock)

### `Affine`

A 2-D affine transform: a point (x, y) goes to (a·x + c·y + e, b·x + d·y + f).

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `a` | number |  | required |  |
| `b` | number |  | required |  |
| `c` | number |  | required |  |
| `d` | number |  | required |  |
| `e` | number |  | required | The move across: px for a layer's transform. |
| `f` | number |  | required | The move down: px for a layer's transform. |

### `Annotation`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `label` | string |  |  |  |
| `properties` | array of string |  |  | The pinned properties (`width`, `fill`, `fontSize`, ...). |
| `category` | string |  |  | Its category's `id` (the `annotationCategories` setting). |

### `AnnotationCategory`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `id` | string |  | required |  |
| `name` | string |  | required |  |
| `color` | [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor) |  | required |  |

### `AutoLayout`

A frame's auto layout.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `mode` | one of `horizontal`, `vertical`, `grid` |  | required |  |
| `wrap` | boolean |  | required |  |
| `gap` | number | pixels | required | Between items along the main axis. |
| `crossGap` | number | pixels | required | Between wrapped lines. |
| `padding` | object: `top`, `right`, `bottom`, `left` |  | required | Between the frame's edges and its items, each side by name. |
| `mainAlign` | one of `min`, `center`, `max`, `spaceBetween`, `spaceAround`, `spaceEvenly` |  | required |  |
| `crossAlign` | one of `min`, `center`, `max`, `baseline` |  | required |  |
| `contentAlign` | one of `auto`, `spaceBetween` |  | required | Wrapping layouts: how the lines share the free space. |
| `gridColumns` | integer |  | required | Grid: the number of columns. |
| `gridRows` | integer |  | required | Grid: the number of rows. |
| `columnTracks` | array of [`GridTrack`](#gridtrack) |  | required | Grid: the columns' sizes (a missing track fills one share). |
| `rowTracks` | array of [`GridTrack`](#gridtrack) |  | required | Grid: the rows' sizes (a missing track fills one share). |
| `strokesIncluded` | boolean |  | required | The frame's inside strokes take up space, as padding does. |
| `reverseZ` | boolean |  | required | The first child paints on top. |

`AutoLayout.padding` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `top` | number | pixels | required |  |
| `right` | number | pixels | required |  |
| `bottom` | number | pixels | required |  |
| `left` | number | pixels | required |  |

### `Bindings`

A layer's links to styles and variables.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `styles` | [`StyleRefs`](#stylerefs) |  |  | The shared styles the layer is linked to: each a `Style` object's `key`. |
| `bound` | object of string |  |  | Variables bound to the layer's own fields, by field (`width`, `cornerRadius`, `characters`, ...); a paint's or effect's are its object's `bound`. |
| `varModes` | object of string |  |  | The variable mode chosen on this layer, by collection `key`. |

`Bindings.bound` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required | The variable's `key`. |

`Bindings.varModes` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required | The mode id. |

### `BlendMode`

How a layer, paint or effect blends with what is below it (`passThrough`: a group or frame that does not blend its children on their own).

Value: one of `passThrough`, `normal`, `darken`, `multiply`, `plusDarker`, `colorBurn`, `lighten`, `screen`, `plusLighter`, `colorDodge`, `overlay`, `softLight` and 7 more.

### `BoardEnd`

Value: object tagged by `kind`: `node`, `point`.

Told apart by `kind`:

- `node`: `node`: integer; `side`: one of `auto`, `top`, `right`, `bottom`, `left`
- `point`: `x`: number; `y`: number

### `BoardItem`

On a board: what this object is.

Value: object tagged by `kind`: `sticky`, `shape`, `connector`, `label`, `stamp`, `ink`, `table`.

Told apart by `kind`:

- `sticky`: `author`: string (optional)
- `shape`: `shape`: one of `rectangle`, `roundedRectangle`, `ellipse`, `diamond`, `triangle`, `speechBubble`, `chevron`
- `connector`: `from`: [`BoardEnd`](#boardend); `to`: [`BoardEnd`](#boardend); `routing`: one of `straight`, `elbow`, `curved`
- `label`: `connector`: integer
- `stamp`: `stamp`: one of `thumbsUp`, `heart`, `plusOne`, `star`, `question`, `check`; `author`: string (optional)
- `ink`: no further members
- `table`: no further members

### `BoardTimer`

Value: object tagged by `kind`: `running`, `paused`.

Told apart by `kind`:

- `running`: `ends`: string
- `paused`: `left`: integer

### `Brush`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `preset` | string |  | required | The brush shape's id. |
| `spacing` | number | fraction | required | Scatter: the distance between copies, in stroke weights. |
| `sizeJitter` | number | fraction | required | Scatter: how much copies vary in size, 0 to 1. |
| `rotationJitter` | number | fraction | required | Scatter: how far copies turn from the path's direction, 0 to 1 (1: up to half a turn). |
| `scatter` | number | fraction | required | Scatter: how far copies stray from the path, in stroke weights. |
| `seed` | integer |  | required | The seed of the repeatable jitter. |

### `ChildLayout`

How a layer sizes itself in its auto layout parent, and its size limits.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `sizingH` | one of `fixed`, `hug`, `fill` |  | required |  |
| `sizingV` | one of `fixed`, `hug`, `fill` |  | required |  |
| `absolute` | boolean |  | required | Placed by its constraints, outside its auto layout parent's flow. |
| `minW` | number | pixels |  |  |
| `maxW` | number | pixels |  |  |
| `minH` | number | pixels |  |  |
| `maxH` | number | pixels |  |  |
| `gridColumn` | integer |  |  | Grid: the column it is anchored in, from 0 (left out: placed automatically). |
| `gridRow` | integer |  |  | Grid: the row it is anchored in, from 0 (left out: placed automatically). |
| `gridColumnSpan` | integer |  | required | Grid: how many columns it spans (0 reads as 1). |
| `gridRowSpan` | integer |  | required | Grid: how many rows it spans (0 reads as 1). |
| `gridAlignH` | one of `min`, `center`, `max` |  |  | Grid: its alignment in its cell (left out: the frame's). |
| `gridAlignV` | one of `min`, `center`, `max` |  |  | Grid: its alignment in its cell (left out: the frame's). |

### `CodeLink`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `language` | string |  | required | `react`, `swiftui`, `compose`, ... |
| `importPath` | string |  |  |  |
| `name` | string |  | required | The code component's name. |
| `snippet` | string |  | required | The code, with `{property}` placeholders. |

### `ColorStop`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `position` | number | fraction | required | Along the gradient, 0 to 1. |
| `color` | [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor) |  | required |  |

### `ConditionalBlock`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `condition` | [`Expr`](#expr) |  |  | Left out: the "else" block. |
| `actions` | array of [`Action`](#action) |  | required |  |

### `Constraints`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `horizontal` | one of `left`, `right`, `leftRight`, `center`, `scale` |  | required |  |
| `vertical` | one of `top`, `bottom`, `topBottom`, `center`, `scale` |  | required |  |

### `Corners`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `radii` | object: `topLeft`, `topRight`, `bottomRight`, `bottomLeft` |  | required | Each corner's radius by name. |
| `smoothing` | number | fraction | required | Corner smoothing, 0 to 1. |

`Corners.radii` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `topLeft` | number | pixels | required |  |
| `topRight` | number | pixels | required |  |
| `bottomRight` | number | pixels | required |  |
| `bottomLeft` | number | pixels | required |  |

### `DecorationLook`

How an underline or strikethrough is drawn.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `style` | one of `solid`, `dotted`, `wavy` |  | required |  |
| `thickness` | [`LineHeight`](#lineheight) |  | required |  |
| `offset` | [`LineHeight`](#lineheight) |  | required | Underlines: from the baseline down to the line's top edge. |
| `skipInk` | boolean |  | required | Underlines break where descenders cross them. |
| `color` | [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor) |  |  | Left out: the text's fills. |

### `Dev`

Handoff: status, annotations, code links, dev resources and measurements.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `devStatus` | one of `none`, `readyForDev`, `completed` |  |  |  |
| `devChanged` | boolean |  |  | Ready for dev, but changed since it was marked. |
| `devNote` | string |  |  | Why the last change to a ready-for-dev layer was made. |
| `annotations` | array of [`Annotation`](#annotation) |  |  |  |
| `codeLinks` | array of [`CodeLink`](#codelink) |  |  | Main components and sets: the code components they are linked to, one per language. |
| `devResources` | array of [`DevResource`](#devresource) |  |  | Links for developers. |
| `measurements` | array of [`Measurement`](#measurement) |  |  |  |
| `snapshot` | [`DevSnapshot`](#devsnapshot) |  |  | What a ready-for-dev frame or section looked like when it was marked. |

### `DevResource`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `url` | string |  | required | Shown and opened, never fetched. |
| `name` | string |  | required |  |

### `DevSnapshot`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `nodes` | array of [`EngineNode`](#enginenode) |  | required | The layer and every layer under it, in pre-order. |

### `DeviceSettings`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `device` | string |  | required | The device a prototype is shown on (empty: none). |
| `background` | [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor) |  | required |  |
| `rotation` | one of `portrait`, `landscape` |  | required |  |
| `finish` | string |  |  | The device's finish (the colour of its body), by name. |
| `customSize` | object: `width`, `height` |  |  | A custom device's screen. |
| `responsive` | boolean |  |  | The presented frame is resized to the screen. |

`DeviceSettings.customSize` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `width` | number | pixels | required |  |
| `height` | number | pixels | required |  |

### `Easing`

Value: object tagged by `kind`: `linear`, `easeIn`, `easeOut`, `easeInOut`, `easeInBack`, `easeOutBack`, `easeInOutBack`, `gentle`, `quick`, `bouncy`, `slow`, `customBezier` and 1 more.

Told apart by `kind`:

- `linear`: no further members
- `easeIn`: no further members
- `easeOut`: no further members
- `easeInOut`: no further members
- `easeInBack`: no further members
- `easeOutBack`: no further members
- `easeInOutBack`: no further members
- `gentle`: no further members
- `quick`: no further members
- `bouncy`: no further members
- `slow`: no further members
- `customBezier`: `x1`: number; `y1`: number; `x2`: number; `y2`: number
- `customSpring`: `mass`: number; `stiffness`: number; `damping`: number

### `EffectValue`

One effect of a layer, told apart by `kind`.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `hidden` | boolean |  |  |  |

Told apart by `kind`:

- `dropShadow`: `color`: [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor); `offset`: [`Vec2`](#vec2); `radius`: number; `spread`: number; `blend`: [`BlendMode`](#blendmode); `showBehind`: boolean
- `innerShadow`: `color`: [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor); `offset`: [`Vec2`](#vec2); `radius`: number; `spread`: number; `blend`: [`BlendMode`](#blendmode); `showBehind`: boolean
- `layerBlur`: `radius`: number; `blurType`: one of `uniform`, `progressive`; `startRadius`: number; `start`: [`UnitPoint`](#unitpoint); `end`: [`UnitPoint`](#unitpoint)
- `backgroundBlur`: `radius`: number; `blurType`: one of `uniform`, `progressive`; `startRadius`: number; `start`: [`UnitPoint`](#unitpoint); `end`: [`UnitPoint`](#unitpoint)
- `noise`: `mode`: one of `mono`, `duo`, `multi`; `size`: number; `sizeY`: number (optional); `density`: number; `color`: [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor); `secondary`: [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor); `opacity`: number; `blend`: [`BlendMode`](#blendmode)
- `texture`: `size`: number; `sizeY`: number (optional); `radius`: number; `clipToShape`: boolean
- `glass`: `lightAngle`: number; `lightIntensity`: number; `refraction`: number; `depth`: number; `dispersion`: number; `frost`: number; `splay`: number

### `EngineNode`

A layer as the engine writes it whole: its kind's members and its own, in one object.

Also has every member of [`NodeKind`](#nodekind).

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `id` | integer |  | required | The layer's id (a `Node` object's `key`). |
| `name` | string |  | required |  |
| `parent` | integer |  |  | A layer: its `key`. |
| `children` | array of integer |  |  |  |
| `hidden` | boolean |  | `false` |  |
| `locked` | boolean |  | `false` |  |
| `opacity` | number | fraction | `1` |  |
| `blend` | [`BlendMode`](#blendmode) |  |  |  |
| `transform` | [`Affine`](#affine) |  |  | As a `Frame`'s. |
| `width` | number | pixels | required |  |
| `height` | number | pixels | required |  |
| `fills` | array of [`PaintValue`](#paintvalue) |  |  |  |
| `strokes` | array of [`PaintValue`](#paintvalue) |  |  |  |
| `stroke` | [`StrokeProps`](#strokeprops) |  |  |  |
| `effects` | array of [`EffectValue`](#effectvalue) |  |  |  |
| `corners` | [`Corners`](#corners) |  |  |  |
| `constraints` | [`Constraints`](#constraints) |  |  |  |
| `layout` | [`AutoLayout`](#autolayout) |  |  |  |
| `childLayout` | [`ChildLayout`](#childlayout) |  |  |  |
| `clip` | boolean |  |  |  |
| `isMask` | boolean |  |  |  |
| `maskType` | one of `alpha`, `vector`, `luminance` |  |  |  |
| `grids` | array of [`LayoutGrid`](#layoutgrid) |  |  |  |
| `guides` | array of [`Guide`](#guide) |  |  |  |
| `exports` | array of [`ExportSetting`](#exportsetting) |  |  |  |
| `interactions` | array of [`Interaction`](#interaction) |  |  |  |
| `overflow` | one of `none`, `horizontal`, `vertical`, `both` |  |  |  |
| `scrollPosition` | one of `scrolls`, `fixed`, `sticky` |  |  |  |
| `styles` | [`StyleRefs`](#stylerefs) |  |  |  |
| `bound` | object of string |  |  | Variable bindings by field, its paints' and effects' as `fills/<i>/<field>`. |
| `varModes` | object of string |  |  |  |
| `boolOp` | one of `union`, `subtract`, `intersect`, `exclude` |  |  |  |
| `constrainProportions` | boolean |  |  |  |
| `source` | integer |  |  | Inside an instance: the main component's layer this one mirrors. |
| `exposed` | boolean |  |  |  |
| `devStatus` | one of `none`, `readyForDev`, `completed` |  |  |  |
| `devChanged` | boolean |  |  |  |
| `devNote` | string |  |  |  |
| `overrides` | array of string |  |  |  |
| `propRefs` | object of string |  |  |  |
| `pluginData` | object of string |  |  |  |
| `annotations` | array of [`Annotation`](#annotation) |  |  |  |
| `codeLinks` | array of [`CodeLink`](#codelink) |  |  |  |
| `devResources` | array of [`DevResource`](#devresource) |  |  |  |
| `measurements` | array of [`Measurement`](#measurement) |  |  |  |
| `board` | [`BoardItem`](#boarditem) |  |  |  |
| `characters` | string |  |  | A text layer's characters. |
| `runs` | array of [`StyleRun`](#stylerun) |  |  | A text layer's ranges whose style differs from its base style. |
| `paragraphs` | array of [`ParaList`](#paralist) |  |  | A text layer's paragraphs' list settings, by paragraph. |

`EngineNode.bound` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required |  |

`EngineNode.varModes` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required |  |

`EngineNode.propRefs` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required |  |

`EngineNode.pluginData` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required |  |

### `ExportSetting`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `size` | [`ExportSize`](#exportsize) |  | required |  |
| `suffix` | string |  | required | Added to the exported file's name. |
| `format` | one of `png`, `jpg`, `svg`, `pdf`, `webp`, `vectorDrawable` |  | required |  |
| `print` | [`PrintSettings`](#printsettings) |  |  | PDF: bleed, printer's marks and colour. |
| `contentsOnly` | boolean |  | `true` | Only the layer itself, else every layer that shows in its area. |
| `includeBoundingBox` | boolean |  | `false` | The layer's own box, cutting off what it paints outside it. |
| `svgOutlineText` | boolean |  | `true` | SVG: text as outlines, else as text elements. |
| `svgIdAttribute` | boolean |  | `false` | SVG: layer names as `id` attributes. |
| `svgSimplifyStroke` | boolean |  | `true` | SVG: strokes as stroke attributes where that is exact. |
| `vdCompat` | one of `bestEffort`, `exact`, `ignore` |  | `"bestEffort"` | Android Vector Drawable: what to do with what a drawable cannot hold exactly. |

### `ExportSize`

Value: object tagged by `kind`: `scale`, `width`, `height`.

Told apart by `kind`:

- `scale`: `value`: number
- `width`: `value`: number
- `height`: `value`: number

### `Expr`

An expression a prototype evaluates when an action runs.

Value: object tagged by `kind`: `value`, `operation`, `mode`, `inMode`.

Told apart by `kind`:

- `value`: `value`: [`VariableValue`](#variablevalue)
- `operation`: `operation`: one of `add`, `subtract`, `multiply`, `divide`, `equals`, `notEqual`, `less`, `lessOrEqual`, `greater`, `greaterOrEqual`, `and`, `or` and 2 more; `args`: array of [`Expr`](#expr)
- `mode`: `collection`: string
- `inMode`: `variable`: string; `mode`: string

### `Flow`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `name` | string |  | required |  |
| `start` | integer |  | required | The frame the flow starts at. |
| `description` | string |  | required |  |

### `Frame`

Where the layer is and its size, one value so two edits never pair one person's position with another's size.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `transform` | [`Affine`](#affine) |  |  | The affine transform into the parent's space (`e`, `f` in px). Left out: no transform. |
| `width` | number | pixels | required |  |
| `height` | number | pixels | required |  |

### `GridTrack`

Value: object tagged by `kind`: `fixed`, `hug`, `fill`.

Told apart by `kind`:

- `fixed`: `value`: number
- `hug`: no further members
- `fill`: `value`: number (optional)

### `Guide`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `vertical` | boolean |  | required | A vertical guide (at an x position), else a horizontal one. |
| `offset` | number | pixels | required | Its position in the page's or frame's own space. |

### `ImageFilters`

Adjustments of an image paint, each from -1 to 1 (0: unchanged).

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `exposure` | number | fraction | required | -1 to 1, 0 unchanged. |
| `contrast` | number | fraction | required | -1 to 1, 0 unchanged. |
| `saturation` | number | fraction | required | -1 to 1, 0 unchanged. |
| `temperature` | number | fraction | required | -1 to 1, 0 unchanged. |
| `tint` | number | fraction | required | -1 to 1, 0 unchanged. |
| `highlights` | number | fraction | required | -1 to 1, 0 unchanged. |
| `shadows` | number | fraction | required | -1 to 1, 0 unchanged. |

### `ImagePreset`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `name` | string |  | required |  |
| `filters` | [`ImageFilters`](#imagefilters) |  | required |  |

### `InstanceOverrides`

Instances and component properties.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `overrides` | array of string |  |  | Inside an instance: the property groups overridden here (`fills`, `characters`, ...; `slot`: the instance's own content). |
| `propRefs` | object of string |  |  | Which component property controls this layer's `visible`, `characters` or `mainComponent`, or which slot property it is (`slot`). |

`InstanceOverrides.propRefs` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required | The property's name. |

### `Interaction`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `trigger` | [`Trigger`](#trigger) |  | required |  |
| `actions` | array of [`Action`](#action) |  | required |  |
| `transition` | [`Transition`](#transition) |  | required |  |
| `duration` | integer | milliseconds | required |  |
| `easing` | [`Easing`](#easing) |  | required |  |
| `delay` | integer | milliseconds |  | Mouse enter, leave, down and up: how long after the gesture the actions run. |

### `LayoutGrid`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `kind` | one of `grid`, `columns`, `rows` |  | required |  |
| `size` | number | pixels | required | Grid: the cell size. Fixed columns or rows: their width or height. |
| `count` | integer |  | required | Columns or rows: how many (0: as many as fit). |
| `gutter` | number | pixels | required |  |
| `offset` | number | pixels | required |  |
| `align` | one of `stretch`, `min`, `center`, `max` |  | required |  |
| `color` | [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor) |  | required |  |
| `hidden` | boolean |  |  |  |

### `LetterSpacing`

A letter spacing: in px, or as a ratio of the font size.

Value: object tagged by `kind`: `pixels`, `ratio`.

Told apart by `kind`:

- `pixels`: `pixels`: number
- `ratio`: `ratio`: number

### `LibrariesSetting`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `enabled` | array of [`LibraryLink`](#librarylink) |  | required | Always empty here: the libraries used are `Library` objects. |
| `store` | integer |  |  | The library store's root, whose layers are `Design.libraryStore`. |
| `components` | array of [`LibraryRecord`](#libraryrecord) |  | required | Always empty here: the copies' records are `LibraryCopy` objects. |
| `styles` | array of [`LibraryRecord`](#libraryrecord) |  | required | Always empty here. |
| `collections` | array of [`LibraryRecord`](#libraryrecord) |  |  |  |
| `variables` | array of [`LibraryRecord`](#libraryrecord) |  |  |  |

### `LibraryLink`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `id` | string |  | required |  |
| `name` | string |  | required |  |
| `path` | string |  | required |  |
| `version` | integer |  | required |  |

### `LibraryRecord`

The record of a copy taken from a library: a component (with `root` and `ids`), or a style, collection or variable (with `local`).

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `library` | string |  | required | The library's id. |
| `key` | integer, or string |  | required |  |
| `local` | string |  |  | Styles, collections and variables: the local copy's id. |
| `root` | integer |  |  | Components: the local copy's root layer. |
| `version` | integer |  | required | The library version copied. |
| `ids` | object of integer |  |  | Components: each library layer id's local layer. |
| `merged` | object of integer |  |  | Components: layers of other copies merged into this one, by their former id. |

`LibraryRecord.ids` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | integer |  | required | A layer: its `key`. |

`LibraryRecord.merged` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | integer |  | required | A layer: its `key`. |

### `LineHeight`

A line height, or a decoration's thickness or offset: `auto` (the font's own), in px, or as a ratio of the font size.

Value: object tagged by `kind`: `auto`, `pixels`, `ratio`.

Told apart by `kind`:

- `auto`: no further members
- `pixels`: `pixels`: number
- `ratio`: `ratio`: number

### `Measurement`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `to` | integer |  |  | The layer measured to. |
| `side` | one of `auto`, `top`, `right`, `bottom`, `left` |  |  | Across one of the layer's own sides. |

### `NodeKind`

What a layer is, told apart by `kind`, with what that kind of layer holds.

Value: object tagged by `kind`: `page`, `frame`, `group`, `section`, `rectangle`, `ellipse`, `polygon`, `star`, `line`, `vector`, `text`, `booleanOp` and 4 more.

Told apart by `kind`:

- `page`: `background`: [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor); `flows`: array of [`Flow`](#flow); `prototype`: [`DeviceSettings`](#devicesettings); `guides`: array of [`Guide`](#guide)
- `frame`: no further members
- `group`: no further members
- `section`: `contentsHidden`: boolean
- `rectangle`: no further members
- `ellipse`: `start`: number; `sweep`: number; `inner`: number
- `polygon`: `count`: integer
- `star`: `count`: integer; `innerRatio`: number
- `line`: no further members
- `vector`: `network`: [`VectorNetwork`](#vectornetwork)
- `text`: `style`: [`TextStyle`](#textstyle); `autoResize`: one of `widthAndHeight`, `height`, `none`, `truncate` (optional); `align`: one of `left`, `center`, `right`, `justify` (optional); `verticalAlign`: one of `top`, `center`, `bottom` (optional); `paragraphSpacing`: number (optional); `paragraphIndent`: number (optional); `list`: one of `none`, `bulleted`, `numbered` (optional); `listSpacing`: number (optional); `hangingPunctuation`: boolean (optional); `hangingList`: boolean (optional); `leadingTrim`: one of `none`, `capHeight` (optional); `maxLines`: integer (optional); `features`: object of boolean (optional); `path`: [`TextPath`](#textpath) (optional)
- `booleanOp`: `op`: one of `union`, `subtract`, `intersect`, `exclude`
- `component`: `description`: string; `props`: object of [`PropDef`](#propdef)
- `componentSet`: `description`: string
- `instance`: `component`: integer; `props`: object of 
- `slice`: no further members

`NodeKind.features` members (variant `text`):

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | boolean |  | required |  |

`NodeKind.props` members (variant `component`):

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | [`PropDef`](#propdef) |  | required |  |

`NodeKind.props` members (variant `instance`):

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` |  |  | required | The value: a boolean, a text, a variant option, a main component's `key`. |

### `NodeProps`

The layer's other values.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `blend` | [`BlendMode`](#blendmode) |  |  | Left out: `passThrough`. |
| `clip` | boolean |  |  | Clips its content (frames). |
| `isMask` | boolean |  |  | Masks the layers above it. |
| `maskType` | one of `alpha`, `vector`, `luminance` |  |  | Left out: `alpha`. |
| `grids` | array of [`LayoutGrid`](#layoutgrid) |  |  |  |
| `guides` | array of [`Guide`](#guide) |  |  | A frame's ruler guides. |
| `exports` | array of [`ExportSetting`](#exportsetting) |  |  |  |
| `boolOp` | one of `union`, `subtract`, `intersect`, `exclude` |  |  | In a boolean group: how this operand combines with the ones below it (left out: the group's). |
| `constrainProportions` | boolean |  |  |  |
| `exposed` | boolean |  |  | A nested instance whose properties show on the main component's instances. |
| `pluginData` | object of string |  |  | Free-form data of plugins and agents. |
| `board` | [`BoardItem`](#boarditem) |  |  |  |

`NodeProps.pluginData` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | string |  | required |  |

### `NodeRegisters`

A layer's registers, as the fields of a `Node` object hold them.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `name` | string |  |  |  |
| `hidden` | boolean |  |  |  |
| `locked` | boolean |  |  |  |
| `opacity` | number | fraction |  |  |
| `kind` | [`NodeKind`](#nodekind) |  | required |  |
| `frame` | [`Frame`](#frame) |  |  |  |
| `stroke` | [`StrokeProps`](#strokeprops) |  |  |  |
| `corners` | [`Corners`](#corners) |  |  |  |
| `layout` | [`AutoLayout`](#autolayout) |  |  |  |
| `childLayout` | [`ChildLayout`](#childlayout) |  |  |  |
| `constraints` | [`Constraints`](#constraints) |  |  |  |
| `prototype` | [`Prototype`](#prototype) |  |  |  |
| `bindings` | [`Bindings`](#bindings) |  |  |  |
| `instance` | [`InstanceOverrides`](#instanceoverrides) |  |  |  |
| `mirrors` | integer |  |  | A layer: its `key`. |
| `dev` | [`Dev`](#dev) |  |  |  |
| `props` | [`NodeProps`](#nodeprops) |  |  |  |

### `PaintValue`

One fill or stroke paint, told apart by `kind`.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `opacity` | number | fraction | required | 0 to 1. |
| `hidden` | boolean |  |  |  |
| `blend` | [`BlendMode`](#blendmode) |  | required |  |
| `colorAlpha` | number | fraction | `1` | The part of `opacity` that is the alpha of a typed solid colour (a colour variable bound to the paint replaces this part only). |

Told apart by `kind`:

- `solid`: `color`: [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor)
- `gradient`: `shape`: one of `linear`, `radial`, `angular`, `diamond`; `stops`: array of [`ColorStop`](#colorstop); `from`: [`UnitPoint`](#unitpoint); `to`: [`UnitPoint`](#unitpoint); `width`: [`UnitPoint`](#unitpoint)
- `image`: `image`: string; `scaleMode`: one of `fill`, `fit`, `crop`, `tile`; `scale`: number; `rotation`: integer; `crop`: [`Affine`](#affine) (optional); `filters`: [`ImageFilters`](#imagefilters)
- `pattern`: `source`: string; `tile`: one of `grid`, `horizontalHex`, `verticalHex`; `scale`: number; `spacing`: [`Vec2`](#vec2); `align`: one of `start`, `center`, `end`

### `ParaList`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `list` | one of `none`, `bulleted`, `numbered` |  | required |  |
| `indent` | integer |  | required | Nesting level, 0 the outermost. |
| `startOffset` | integer |  | `0` | A numbered list starting at this paragraph counts from `startOffset + 1`. |

### `PrintSettings`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `bleed` | number | pixels | required | Bleed around each page (a PDF page has one point per px). |
| `cropMarks` | boolean |  | required |  |
| `bleedMarks` | boolean |  | required |  |
| `cmyk` | boolean |  | required | CMYK colour instead of RGB. |

### `PropDef`

A component property, told apart by `kind`.

Value: object tagged by `kind`: `boolean`, `text`, `instanceSwap`, `variant`, `slot`.

Told apart by `kind`:

- `boolean`: `default`: boolean
- `text`: `default`: string
- `instanceSwap`: `default`: integer; `preferred`: array of integer (optional)
- `variant`: `options`: array of string; `default`: string
- `slot`: `preferred`: array of integer

### `Prototype`

A layer's prototype interactions and scrolling.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `interactions` | array of [`Interaction`](#interaction) |  |  |  |
| `overflow` | one of `none`, `horizontal`, `vertical`, `both` |  |  | How the frame scrolls in a prototype. |
| `scrollPosition` | one of `scrolls`, `fixed`, `sticky` |  |  | How the layer moves when its frame scrolls. |

### `Reaction`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `emoji` | string |  | required |  |
| `users` | array of string |  | required | Who left it. |

### `Region`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `loops` | array of array of integer |  | required | Each loop: segment indices. |
| `winding` | one of `nonZero`, `evenOdd` |  | required |  |

### `Segment`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `a` | integer |  | required | The start vertex: its index. |
| `b` | integer |  | required | The end vertex: its index. |
| `ta` | [`Vec2`](#vec2) |  | required | The handle at `a`, relative to it. |
| `tb` | [`Vec2`](#vec2) |  | required | The handle at `b`, relative to it. |

### `StrokeCap`

Value: one of `none`, `round`, `square`, `lineArrow`, `triangleArrow`, `reversedTriangle`, `circleFilled`, `diamondFilled`.

### `StrokeJoin`

Value: one of `miter`, `bevel`, `round`.

### `StrokeProps`

The stroke geometry every stroke paint of a layer shares.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `weight` | number | pixels | required |  |
| `align` | one of `inside`, `center`, `outside` |  | required |  |
| `sides` | object: `top`, `right`, `bottom`, `left` |  |  | Rectangles and frames: the weight of each side, by name. |
| `capStart` | [`StrokeCap`](#strokecap) |  | required |  |
| `capEnd` | [`StrokeCap`](#strokecap) |  | required |  |
| `join` | [`StrokeJoin`](#strokejoin) |  | required |  |
| `miterLimit` | number | fraction | required | The longest mitre, as a multiple of the weight. |
| `dashes` | array of number |  | required | The dash pattern (dash, gap, ...); empty: solid. |
| `widthProfile` | [`WidthProfile`](#widthprofile) |  |  | A variable width: the width at points along the path. |
| `brush` | [`Brush`](#brush) |  |  | A brush the stroke is drawn with instead of a plain band. |

`StrokeProps.sides` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `top` | number | pixels | required |  |
| `right` | number | pixels | required |  |
| `bottom` | number | pixels | required |  |
| `left` | number | pixels | required |  |

### `StyleRefs`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `fill` | string |  |  |  |
| `stroke` | string |  |  |  |
| `effect` | string |  |  |  |
| `grid` | string |  |  |  |
| `text` | string |  |  |  |

### `StyleRun`

A range of characters whose style differs from the base style.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `start` | integer |  | required | From this character. |
| `end` | integer |  | required | To this character, not included. |
| `style` | [`TextStyle`](#textstyle) |  | required |  |

### `StyleValue`

What a shared style sets, told apart by `kind`.

Value: object tagged by `kind`: `paint`, `text`, `effect`, `grid`.

Told apart by `kind`:

- `paint`: `paints`: array of [`PaintValue`](#paintvalue)
- `text`: `style`: [`TextStyle`](#textstyle)
- `effect`: `effects`: array of [`EffectValue`](#effectvalue)
- `grid`: `grids`: array of [`LayoutGrid`](#layoutgrid)

### `TextPath`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `d` | string |  | required | SVG path data in the layer's own space (px). |
| `start` | number | fraction | required | Where the text starts along the path, 0 to 1 by length. |
| `flip` | boolean |  | `false` | On the other side of the path, running the other way. |

### `TextStyle`

Character formatting.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `fontFamily` | string |  | required |  |
| `fontStyle` | string |  | required | The style name, such as `Semi Bold Italic`. |
| `fontSize` | number | pixels | required |  |
| `lineHeight` | [`LineHeight`](#lineheight) |  | required |  |
| `letterSpacing` | [`LetterSpacing`](#letterspacing) |  | required |  |
| `decoration` | one of `none`, `underline`, `strikethrough` |  | required |  |
| `decorationLook` | [`DecorationLook`](#decorationlook) |  |  | Left out: the font's own solid line. |
| `case` | one of `original`, `upper`, `lower`, `title`, `smallCaps` |  | required |  |
| `fills` | array of [`PaintValue`](#paintvalue) |  |  | The characters' own paints (left out: the layer's fills). |
| `link` | string |  |  | A hyperlink. |
| `variations` | object of number |  |  | Variable font axis values in user space, by four-letter axis tag (`wght`: 550). |
| `styleId` | string |  |  | The text style these characters are linked to: a `Style` object's `key`. |

`TextStyle.variations` members:

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `*` | number |  | required |  |

### `Transition`

Value: object tagged by `kind`: `instant`, `dissolve`, `smartAnimate`, `moveIn`, `moveOut`, `push`, `slideIn`, `slideOut`.

Told apart by `kind`:

- `instant`: no further members
- `dissolve`: no further members
- `smartAnimate`: no further members
- `moveIn`: `direction`: one of `left`, `right`, `top`, `bottom`
- `moveOut`: `direction`: one of `left`, `right`, `top`, `bottom`
- `push`: `direction`: one of `left`, `right`, `top`, `bottom`
- `slideIn`: `direction`: one of `left`, `right`, `top`, `bottom`
- `slideOut`: `direction`: one of `left`, `right`, `top`, `bottom`

### `Trigger`

Value: object tagged by `kind`: `onClick`, `onHover`, `onPress`, `onDrag`, `mouseEnter`, `mouseLeave`, `mouseDown`, `mouseUp`, `afterDelay`, `keyPress`.

Told apart by `kind`:

- `onClick`: no further members
- `onHover`: no further members
- `onPress`: no further members
- `onDrag`: no further members
- `mouseEnter`: no further members
- `mouseLeave`: no further members
- `mouseDown`: no further members
- `mouseUp`: no further members
- `afterDelay`: `delay`: integer
- `keyPress`: `key`: string

### `UnitPoint`

A point in the layer's unit box: `{x, y}`, 0 to 1 across and down.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `x` | number | fraction | required | Across, 0 at the left edge, 1 at the right. |
| `y` | number | fraction | required | Down, 0 at the top edge, 1 at the bottom. |

### `VariableValue`

A variable's value in one mode, told apart by `kind`.

Value: object tagged by `kind`: `color`, `number`, `string`, `boolean`, `alias`.

Told apart by `kind`:

- `color`: `color`: [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor)
- `number`: `number`: number
- `string`: `string`: string
- `boolean`: `boolean`: boolean
- `alias`: `variable`: string

### `Vec2`

An offset or a gap in px: `{x, y}`.

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `x` | number | pixels | required | Across. |
| `y` | number | pixels | required | Down. |

### `VectorNetwork`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `vertices` | array of [`Vertex`](#vertex) |  | required |  |
| `segments` | array of [`Segment`](#segment) |  | required |  |
| `regions` | array of [`Region`](#region) |  | required | The filled regions. |

### `Vertex`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `x` | number | pixels | required |  |
| `y` | number | pixels | required |  |
| `radius` | number | pixels | required | The corner radius at this point (0: sharp). |
| `mirror` | one of `none`, `angle`, `angleAndLength` |  |  | How the two handles follow each other (left out: from the handles). |
| `cap` | [`StrokeCap`](#strokecap) |  |  | Left out: the layer's. |
| `join` | [`StrokeJoin`](#strokejoin) |  |  | Left out: the layer's. |

### `Vote`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `perPerson` | integer |  | required | How many votes each person has. |
| `scope` | [`VoteScope`](#votescope) |  | required | What the vote is on. |
| `ended` | boolean |  | required |  |
| `by` | string |  |  | Who started it. |

### `VoteScope`

Value: object tagged by `kind`: `all`, `stickies`, `only`.

Told apart by `kind`:

- `all`: no further members
- `stickies`: no further members
- `only`: `ids`: array of integer

### `WidthPoint`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `t` | number | fraction | required | Along the path by length, 0 at its start, 1 at its end. |
| `scale` | number | fraction | required | The width here, as a multiple of the weight. |
| `bias` | number | fraction | `0` | How much wider the right side is than the left, -1 to 1. |

### `WidthProfile`

| Member | Value | Unit | Default | Meaning |
| --- | --- | --- | --- | --- |
| `points` | array of [`WidthPoint`](#widthpoint) |  | required |  |

## Shared types

The shared types this format stores, defined in kition-sdk:

- [`kdm.Color`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcolor)
- [`kdm.CommentAnchor`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcommentanchor)
- [`kdm.CommentMentions`](https://github.com/KitionAI/kition-sdk/blob/main/docs/platform/shared-types.md#kdmcommentmentions)

## Not yet described

The schema describes every value.

<!-- kition-format:end -->

## A minimal file

A `content.json` with one page holding a card frame with a white fill and a text layer whose second
word is bold:

```json
{
  "kdm": 1,
  "kit": "kit.design",
  "docId": "01a2496f-21f1-753c-b39d-f745c55bc790",
  "schemaVersion": 1,
  "objects": {
    "design": {
      "$type": "Design",
      "nodes": [[0, "p1"], [1, "f1"], [2, "t1"]],
      "settings": { "documentColors": [], "name": "Card" }
    },
    "p1": {
      "$type": "Node",
      "key": 1,
      "name": "Page 1",
      "kind": { "kind": "page", "background": { "rgb": "#F5F5F5" }, "flows": [], "guides": [],
                "prototype": { "device": "None", "background": { "rgb": "#1E1E1E" }, "rotation": "portrait" } },
      "frame": { "width": 0, "height": 0 }
    },
    "f1": {
      "$type": "Node",
      "key": 2,
      "name": "Card",
      "kind": { "kind": "frame" },
      "frame": { "transform": { "a": 1, "b": 0, "c": 0, "d": 1, "e": 40, "f": 40 }, "width": 320, "height": 200 },
      "fills": ["a1"],
      "corners": { "radii": { "topLeft": 8, "topRight": 8, "bottomRight": 8, "bottomLeft": 8 }, "smoothing": 0 },
      "props": { "clip": true }
    },
    "a1": {
      "$type": "Paint",
      "paint": { "kind": "solid", "color": { "rgb": "#FFFFFF" }, "opacity": 1, "blend": "normal" }
    },
    "t1": {
      "$type": "Node",
      "key": 3,
      "name": "Title",
      "kind": { "kind": "text", "style": { "fontFamily": "Inter", "fontStyle": "Regular", "fontSize": 12, "lineHeight": { "kind": "auto" },
                "letterSpacing": { "kind": "ratio", "ratio": 0 }, "decoration": "none", "case": "original" } },
      "frame": { "transform": { "a": 1, "b": 0, "c": 0, "d": 1, "e": 16, "f": 16 }, "width": 120, "height": 15 },
      "text": [
        { "insert": "Hello ", "attributes": { "fontFamily": "Inter", "fontStyle": "Regular", "fontSize": 12, "lineHeight": { "kind": "auto" },
            "letterSpacing": { "kind": "ratio", "ratio": 0 }, "decoration": "none", "case": "original" } },
        { "insert": "world", "attributes": { "fontFamily": "Inter", "fontStyle": "Bold", "fontSize": 12, "lineHeight": { "kind": "auto" },
            "letterSpacing": { "kind": "ratio", "ratio": 0 }, "decoration": "none", "case": "original" } },
        { "insert": "\n" }
      ]
    }
  }
}
```

- `kdm`, `kit`, `docId`, `schemaVersion`: the KDM version, the kit, the document's id (the one
  `meta.json` names) and its minimum schema version.
- `objects`: every object by its id; `design` is the root.
- The root: `nodes` is the layer tree, `[depth, object id]` in order (the page at depth 0, the card
  under it, the text under the card); `settings` holds the file's name and its document colours.
- The page: `key` 1 is its id as the kit's tools give it; its `kind` holds its background colour,
  its prototype flows, device and ruler guides; its `frame` is empty (a page has no size).
- The card: a frame 320 × 200 pixels at (40, 40) on the page (`transform` is `{a, b, c, d, e, f}`,
  `e` and `f` the position), clipping its content (`props.clip`), with 8-pixel corners and one fill,
  the `Paint` object `a1`.
- The text layer: its `kind` holds its base style (12-pixel Inter, automatic line height); its
  `text` field holds the characters and a final line break, every character carrying its style's
  fields as marks, `world` in `Bold`.
