# kit.design editor (web/)

The Design kit's own editor: a React app on `@kition/sdk/editor` that rebuilds the upstream editor's
UI. A host (Kition, or `dev.html` here)
shows it in an iframe over the Kit UI protocol; the engine (`bindings/wasm`) runs in a worker.

```sh
pnpm install
sh scripts/build-engine.sh   # engine → public/engine, fonts → public/resources/fonts (from ../kition-fonts)
pnpm dev                     # http://127.0.0.1:5196/dev.html
pnpm typecheck && pnpm build
pnpm test:flow               # Chromium and WebKit, through the dev host
```

`tests/hand/` drives the editor the way a person does, with real pointer and keys only (no command
run in place of a gesture), and reads the result back from the engine: `test:hand-input` (keys,
text, input methods, the clipboard), `test:hand-canvas` (gestures, the view, guides, auto layout
handles, vectors) and `test:hand-accept` (what a pointer event costs, the thirty things of a
designer's first ten minutes in `first-ten-minutes.mjs`, and a whole login screen in `login.mjs`).
One file runs alone with `node tests/hand/<name>.mjs chromium` (or `webkit`); `DESIGN_ORIGIN`
reuses a running dev server, `HAND_SHOTS=<folder>` keeps the acceptance tests' screenshots.

## How it fits kit-editor's frame

The upstream editor has no menu bar: its main menu sits under the logo in the left rail. The kit
still draws kit-editor's `EditorFrame`, in **Menus** display (`kit.json` `ui.display: "menus"`):
its top bar holds the engine's menus (File … Libraries, from the engine's catalog) and, at its
right, the comments button, the save state, Ask Agent and More (the display modes; Undo and Redo
are in the Edit menu, and first in Classic's ribbon), which keeps the frame contract (host buttons, hidden
and disabled elements, read-only, display modes, the command dialogs, Save through the host, Cmd+S
and the engine's shortcuts). Everything under the top bar is the upstream layout (`Shell`): rail,
left panel, canvas, floating toolbar, right panel; under it the frame's status bar with its zoom
control. Classic shows the frame's command row above the same layout; View > Panels > Show/Hide
UI hides the panels, toolbar and help button (Escape with nothing selected shows them). The logo
button still opens upstream's main menu.

The actions every kit shares (KitCommon 1.0) are the frame's: File ▸ Export ▸ and Mod+Shift+E open
its export dialog (the scopes and fields come from `App.tsx`'s
`useExportOptions`, the files from `file.export`), the comments button and panel list the threads
(`comment.list`; the kit draws the pins and the thread beside its pin, `src/comments/`), Mod+F
opens the find bar (`edit.find`, `edit.replace`) and File ▸ Properties… the properties dialog
(`file.properties`). The File menu's shared rows come from `fileMenu`.

The right panel's header is its Design and Prototype tabs with the Present split button at the
row's end: Kition shares files itself and has no live session, so there is no Share button and no
people menu. Present asks for the `present` UI request (the prototype package draws the player);
Preview runs `proto.preview`. Menu rows that kit-editor's rules would draw with one icon get their
own in `src/menus/commandIcons.ts`. An edit saves itself a moment later (the frame's `autosave`;
tests that need unsaved edits set `localStorage` `kit.design.autosave` to `off` first).

## Folders

| Folder | What |
|---|---|
| `src/kit/` | context, hooks, types, UI requests, F6 regions |
| `src/ui/` | the control kit (below) |
| `src/shell/` | layout, rail, toolbar pill and flyouts, right header, help, shell keys |
| `src/canvas/` | `DesignCanvas` (kit-editor canvas, page background, chrome, auto layout handles), `chrome.ts`, and `engineOverlays.ts` (the engine's overlays in the upstream style) |
| `src/left/` | `LeftPanel`: the top row (Collapse panel; no document name, the host names the document), Pages, Layers, Assets and libraries, Local variables, the variable and style pickers |
| `src/design/` | `DesignPanel`: the section router and the structure sections |
| `src/paint/` | `PaintSections`: Typography, Fill, Stroke, Effects; the colour picker (`ColorPicker`, and `TargetColorPicker` on engine paints) and its canvas handles |
| `src/prototype/` | `PrototypePanel`, the interaction editor and the player |
| `src/dev/` | `DevPanel`, Dev Mode's Inspect, and version history (the host's checkpoints, `checkpoints.ts`) |
| `src/menus/` | `MainMenu` and the top bar's menus from one model (`model.ts`), the keymap and key dispatcher, `ActionsPalette`, the canvas context menu, `MenusHost` (mounted in the canvas cell) |
| `src/dialogs/` | the dialogs (`openDialog(kind, data)`), the dialog window |
| `src/comments/` | comment pins (Tessera's `CommentMarker`) and the thread or new comment beside a pin (`CommentThread`, `CommentComposer`) |

## Extension points

Everything a panel needs comes from `src/kit/hooks.ts`:

- `useDesignKit()`: `{ inspect, run, query, invoke, interaction, viewTo, refresh, canvas, tools, ui, t, strings, readOnly, toast }`.
- `useInspect()`: the engine's `inspect()` (`DesignInspect` in `kit/types.ts`): pages, selection,
  selection area (`selectionArea`), tool, editing modes, area.
- `useSelection()`: `{ ids, count, bounds, set, toggle, clear }`.
- `useQuery(name, params?, { skip? })`: a panel query (`bindings/wasm/src/query.rs`); re-run after every change of the document or selection, cached and deduplicated per
  revision; the previous answer stays until the next arrives.
- `useRun()`: `run(command, params)` answers the parsed result, or null after a toast with the
  engine's error. Commands that only ask for UI answer `uiRequests`; listen with
  `useUiRequest(kind, handler)` from `kit/requests.ts` (kinds: `panel.*`, `dialog.*`,
  `contextMenu`, `variables`, `present`, `open.help`, …; the shell answers the `panel.*` ones).
- `useInteraction()`: `const i = interaction('Padding'); i.update('node.set', …); await i.commit()`
  (or `cancel()`): a drag or scrub as one undo step, through the binding's
  `beginInteraction`/`commitInteraction`/`cancelInteraction`; updates are coalesced (the latest
  waits while one runs). Without those extras each update is its own step.
- `useNumberProp(ids, prop, label, valueOf?)`: `onChange`, `onRelative` and `onCancel` for a
  `NumberField` (spread them on it) that writes `node.set { ids, props: { [prop]: v } }`, a scrub
  as one undo step, and relative edits of a mixed value per layer (`command.batch`).
- `useChecked()`: View and Preferences toggles that are on. `useView()`: the canvas view (zoom,
  document point at the top-left, size). `designKit.viewTo(command)`: move the view where a View command
  takes it (`viewTarget`).
- Keyboard regions: put `{...regionProps('layers' | 'properties' | …, label)}` on a region root and
  `data-design-prefer` on the control F6 should land on (the selected layer row).
- The colour picker (`src/paint`): `<ColorPicker paint onChange={(paint, phase) => …} onClose />`
  is controlled (`phase` is `live` during a drag, `done` when an edit is complete; `paint.ts`
  reads and writes the engine's paint JSON). To edit an engine paint, open the shared picker with
  `openPicker(target)` or the UI request `picker.open` (`{ target: 'paint' | 'effect' |
  'selectionColor' | 'textRange' | 'pageBackground' | 'variable' | 'style', …fields }`); it writes
  with the target's command, a drag as one undo step, and draws gradient, crop and progressive blur
  handles on the canvas.
- Canvas overlays (`src/canvas/overlays.tsx`): `useCanvasOverlay(key, element)` shows HTML over the
  canvas while mounted; `registerCanvasLayer(key, Component)` mounts a component with the canvas.

Buttons, checks and text fields are Tessera's (`@kition/tessera/ui`): `Button`, `IconButton`
(`pressed` for an icon toggle), `Checkbox` (`indeterminate` for mixed), `RadioGroup` and
`TextInput` (a property field: `mode="property"` (no spell check), `onCommit` on Enter or blur,
Escape puts the value back, the focus selects all; `onDone={fieldDone}` from `src/kit/focus.ts`
gives the keyboard back to the editor), `Button variant="link"` for an accent text link,
at `size="2xs"` (24 px) in panels and dialogs, `3xs` (18 px) for the smallest, `sm` (32 px) for the toolbar's tools. An
`IconButton` names itself with `label` and keeps the editor's tooltip with `data-tip` and
`tooltip="none"` (no native `title`). Segmented groups are Tessera's `Segmented` at `size="2xs"`
with `tooltip="none"`, `className="design-segmented"` and `segments={tipped([...])}` (each icon
cell's label as its `data-tip`, the editor's tooltip), `cellWidth`, `fill` for text cells, `value={null}` for none pressed.
A text cell that shows less than its name (Type settings' "U") takes `name` ("Underline"). A paint's
swatch is Tessera's `SwatchButton` with `{...swatchLook(paint)}` (`src/paint/Swatch.tsx`: a solid
colour opaque on the left and with its alpha on the right, a gradient's strips, an image or pattern
tile with its icon); a colour alone takes `color`. The font picker's list is a `ListBox` (`virtual`,
"Recent" and "All fonts" as `groups`, `focus="list"` with the active row held by the picker, so the
arrows typed in its search move it).
Menus are Tessera's `ContextMenu` opened beside an element or a point (`anchor`, `side`, `align`,
`offset`, `minWidth`, `maxHeight`, `testId`; `flip={false}` for a menu that must stay above its
button), drawn at the end of the page (`portal`), with `returnFocus={menuReturn}` from
`src/kit/focus.ts` (the keyboard goes back to the editor, or to the field or canvas that had it);
a submenu's flyout is `${testId}-menu`. Their rows are Tessera's (`MenuItem`, `SubMenu`,
`MenuSeparator`); `menuRows(entries)` (`src/ui/menuRows.tsx`) draws a `MenuEntry[]` list (`label`,
`shortcut`, `checked`, `icon`, `indent`, `art`, `onHover`, `disabled`; `submenu`, `separator`,
`custom`). Dropdowns are Tessera's `MenuSelect` with `{...DROPDOWN}` (`src/ui/menuSelect.ts`: 24 px,
the menu under the button, the panels' filled look, the keyboard back to the editor), `label`,
`mixed` (or `placeholder`), `icon` or `color`, `checks`, `width`, `menuWidth`, `testId` (each row
`${testId}-${value}`) and `data={dropdownTip(options, value)}` where a choice can be too long to
show; a choice whose button text differs from its row takes `buttonLabel` ("Fixed gap" for the
row "Fixed"), choices under a heading `group`. A dropdown-looking button whose menu runs actions,
draws art at a row's end or is a check list of several (sizing, stroke caps and width profiles,
easing, status, component property bindings, Add measurement) is Tessera's `MenuButton` with
`{...useDropdownButton({ label, … }).props}` (`src/ui/dropdownButton.tsx`: its trigger Tessera's
`Button` in the same look, the menu under it at least as wide (`matchWidth`), the keyboard back to
the editor; with `escapeToButton`, as Dev Mode's Status, Escape gives it back to the button)
and `menuRows` rows; letters typed on it pick nothing. Popovers (type settings, the font picker, export options, the Dev palette, a comment
thread) are Tessera's `AnchoredPanel` (`className="design-popover"`) with `ownKeys` (Escape in it
closes it, and no key in it reaches the editor's tools), `initialFocus` for the field that takes
the keyboard as it shows (the font search, a comment's field), and `<KeyboardReturn />` or
`useKeyboardReturn()` from `src/kit/focus.ts` (the keyboard goes back to the editor when it goes);
the button that opens one only toggles it (Escape on the button closes the popover: Tessera's
layer stack counts its anchor as inside for presses only). Tab strips are Tessera's
`Tabs` at `size="2xs"` with `className="design-tabs …"` (the editor's flat look in `src/app.css`). Dialogs are Tessera's `Dialog` with `modal={false} escapeFrom="anywhere" closeButton
portal className="design-dialog"` (`foldable` and `design-dialog-plain` for Find and replace;
`width` is the content's; Keyboard shortcuts is the frame's searchable list, opened with
`useFrameShortcuts()`, with the keymap's other keys, tool letters and gestures as `shortcuts` rows); `src/dialogs/DialogHost.tsx`
gives the keyboard back when one closes. The kit's own floating windows (the colour picker, the
style and variable pickers, Local variables and its Edit variable panel, the interaction editor)
are on Tessera's layer stack with `useLayer(open, ref, { onEscape, onPressOutside })` and its
`onKeyDown` on their root: Escape closes the topmost layer that takes Escape, so a menu or popover
opened over a window closes first, and a field's own Escape (a drag, a typed edit) keeps the key.
The prototype preview pane is on the stack too, taking neither Escape nor presses.
Text fields drawn in the panels' filled look take `className="design-text"` (TextInput and
Textarea at `size="2xs"`); a search field adds `prefix={<SearchIcon size={12} />}`,
`clearable` (Tessera's clear button at its end while it holds text) and
`wrapperClassName="design-search …"` (the glass, and the box's geometry). A rename in a Tessera
list is the list's own (`renaming`, `onRename`, `renameTestId`); elsewhere (a style or variable
folder) it is `RenameInput` (`src/left/fields.tsx`: Tessera's `RenameField` in the
row's box). The layers tree is Tessera's `TreeView` and the pages list Tessera's `ListBox` (rows 32
tall at a 38 pitch, `rowPitch`; the layers `virtual`, the tree's own keys off because the engine
holds the selection), both dragged with `pointerDrag` (a floating `preview` of the label, Tessera's
drop line in the accent colour; the pages list leaves Space to the editor, `pageKeys={[' ']}`, so
it pans the canvas); the local styles are a `ListBox` with `groups` for folders and the same drag,
by the grip only (`handle`). Lists whose rows apply something on a click (the Assets
styles, the pickers' variables, the Comments threads, the export presets, Dev Mode's properties)
are Tessera's `ListBox` with `selectionFollowsFocus={false}` (the arrows move, Enter, Space or a
click applies) and `selected={[]}` (or the open row), `groups` for headings, the row's kit content
in `label`, `lead`, `trailing`, its tooltip in `data: { tip }`; a section that folds (the Export
preview, the Frame tool's preset categories, the Assets folders and libraries, a style folder) is
Tessera's `Disclosure` (`open`/`onOpenChange`, the old trigger's test id in `triggerProps`); the
style picker's grid is Tessera's `Gallery`.
Number fields are Tessera's `NumberField` with `{...fieldProps(value, { suffix, precision })}`
(`src/ui/fields.ts`: 24 px, two decimals, a step a pixel with Pointer Lock, the value selected on
focus, Design's field math through `parseNumberExpression` (`10+5`, `50%` of the value, `10x2`,
relative `+10`, `*2`, `/2`), a suffix kept in the text (`22%`), the editor's tooltips, the
keyboard back to the editor after Enter or Escape, and the panels' filled look `design-number`);
a text lead's tooltip is `{...leadTip(t('X position'))}`, an icon lead `{...iconLead(Icon, tip)}`,
a field with no lead `label={…} lead={false}`. Its actions come from `useNumberProp`,
`usePropField`/`useCommandField` (`src/design/hooks.ts`) or `fieldActions(commit, drag)`: typed,
stepped and relative values as a `NumberEdit`, a drag's previews through a `FieldDrag` (one undo
step, Escape cancels it), a mixed selection's scrub, arrows and `+10` per layer (`onRelative`); a
field that only commits takes `onChange={committed(write)}`. The typography spacing fields (line
height, letter spacing, paragraph spacing) read what is typed with Design's own parser
(`src/paint/spacing.ts`: `Auto`, `150%`, `24px`, a bare number in the current unit) as `parse`,
a word or another unit through `onTextEntry`, and show Auto as `valueText`. `BindableField`
(`src/design/fields.tsx`) adds the variable button (`addon`) and the bound chip (`bound`).
The kit's own controls (`src/ui/index.ts`), sized and coloured to the upstream editor's metrics:
`SectionHeader`
(actions; a dim section's header is its "+"), `Row`, `SubLabels`, `Separator`, `Note`,
`columnWidth`.
Tooltips: any element with `data-tip="Label  ⇧L"` (use `tip(label, shortcut)`). Toasts:
Tessera's `toast.info(text)` or `toast.error(text)` (kit-editor's frame draws them; `src/main.tsx`
configures them one at a time, bottom-centred above the toolbar, test id `design-toast`). Icons: Tessera's, `<LayersIcon size={16} />` from `@kition/tessera/icons/react`;
controls take the component (`icon={PlusIcon}`, typed `IconComponent`), never a name. Never pass a
stroke width. Icons draw plain line; the toolbar and its flyouts show the tool icons' accents
(`--tessera-icon-accent-opacity` in `src/app.css`). The canvas chrome draws them with `drawIcon`
from `@kition/tessera/icons`.

Styles: only the `--design-*` tokens in `src/app.css`, the type classes (`design-r11`, `design-s11`,
…) and the metrics variables. The tokens' block at the top of `app.css` maps them from the host's
theme (`--kit-*`, light or dark as the host's skin is) and Tessera's tokens (`--kui-*`), so the
editor, its menus and toasts included, follow the skin; only content colours (the canvas, component
purple, guides, Dev statuses) keep values of their own. The accent is `--kit-primary`: the kit's
brand green (`ui.brand` in `kit.json`) when the host themes the kit with it, as Kition and the
development host do. Add a panel's CSS to `app.css` under its own heading, or a CSS file next to it.

Strings (`src/strings.ts`): `t('English label')` translates through the upstream catalog of the
host's locale (`src/i18n/*.toml`, `[ui]`); `strings.command(id, english)` and
`strings.menuLabel(id, english)` use `[commands]` and `[menu]`. A label the catalogs lack goes into
`PHRASES['zh-CN']`; keys of the editor's own (not upstream text) go into `CATALOGS` (en-US and
zh-CN). The editor follows the host's locale changes.

## Open engine requests

- Canvas chrome: a section's size on screen (for "Contents hidden" inside hidden sections).
- A node link scheme (`kition-design://node/<id>`) that `comment.goto`-like commands accept;
  `comment.goto { ids }` and `comment.goto { view }` move the engine's view, which the kit's canvas
  does not follow (the editor zooms and pans itself).

## kit-editor and Tessera requests

- kit-editor lets a kit draw engine overlays itself (`overlayStyle`, `drawOverlay`) and
  put chrome under them (`decorateUnder`); `src/canvas/engineOverlays.ts` draws them in the
  upstream style. The overlays still carry no semantic role, so the drawer reads upstream's kinds
  back from their sizes (anchor 8: a selection corner; 7, 9, 11: points; a guide-red line before
  a measure: its distance label). The Kition platform's `handle` roles (`docs/platform/sets/pointer.md`) would make that
  exact.
- kit-editor has no API to toggle Focus (View > Show/Hide UI); the menus send the frame its own
  Mod+\\ key. The frame binds only a command's first shortcut: the editor dispatches the others.
- kit-editor's `view()` and `onView` report the view before the canvas put its frame on whole
  device pixels (up to half a device pixel off what is drawn); the editor reads the view it drew
  (`placedView` in `src/canvas/view.ts`) until they report that one.
- A key pressed while the engine answers is replayed without its key code, so the editor sends a
  modifier pressed while hovering 120 ms later and not at all when it is part of a shortcut.
- kit-editor's text field sends no composition updates and stays where it is: the editor shows the
  composition and moves the field to the caret itself (`src/canvas/inputMethod.ts`).
- Kits have no entry for keys in their own order before kit-editor's: the vector edit tool letters
  go through the frame's `onKeyDown` (`src/shell/keys.ts`).
