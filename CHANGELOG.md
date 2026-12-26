# Changelog

## Unreleased

- Closing a design after a save keeps the text that was still being typed, or the gesture still held, while the save ran, also when you finished it before the file was written. The design was marked as saved without it.
- A change someone else makes, or a picture that arrives, while you type or drag leaves your text and your gesture as they are. A new text could be gone.
- When someone else changes the text you are typing in, or resizing, both stay: their words and yours, their look and yours. Your next letter put your text over theirs.
- What two people write at one place of a text comes out in the same order for both, and a letter someone deletes stays deleted when you paste or type elsewhere in the text. After a long paste it came back.
- Letters you selected in a text stay selected, and only those, when someone else writes beside them. Your next letter deleted theirs too.
- Giving up a composition over selected text (Chinese, Japanese or Korean input) leaves the text as it was. It was deleted when the composition began.
- An agent's change, or its undo, while you type in a text is a step of its own, and you go on typing at the same letter. It went into your step, or ended your typing. While you compose or drag, the agent is told to try again.
- Undoing back to the design as it was saved shows it as saved. It still said there were unsaved changes.
- A page an agent adds before another page is one step to undo, and so is a `node.transform` that moves, turns, scales or mirrors at once. Each took one step per change.
- After an undo and a new edit, each Undo takes back one edit. One of them could take an older edit with it.
- Undo is off once there is nothing left it can take back. After more than 100 edits it stayed on and did nothing.
- When someone else deleted the layer your last step changed, Undo takes back the step before it. It did nothing, and a later Undo or Redo could go one step too far.
- A double-click with the pen adds no extra point after more than 100 edits either.
- Looking at an older version, or resting the pointer on a text style, no longer writes what is shown into the design, for you or for the others in it. What you type while a style is tried on stays.
- A design file that a newer Kition Design saved is refused with that reason. An older stored state opened in its place, and the next save wrote it over the file. A published library that this version cannot read stays in the file as it is, and the editor says so.
- When another program saves the file of an open design, the design takes all of it, the comments and pictures too. The next save wrote the old ones back.
- Save as Kition design waits until every image is kept, and says why when one is not. The new file could open without its images. A design that keeps changing while it is read is not saved, and the editor says so.
- Replace changes the match that is shown, or none. When none is shown yet, or you selected something else since, it shows the first one. It changed one you were not looking at.
- `edit.replace` with ids on several pages replaces on all of them; it answered success after the first one's page. A change to any other layer of those pages no longer refuses it.
- A width an agent sets alone leaves an automatic height automatic. One `node.set` is one step to undo, however many layers it names, and changes nothing when one of them is refused.

## 0.2.2026122601

- A host's steps through the tools (`origin: "system"`) take the parameters and ids `design_commands` lists, on a file that is open too, and answer the same ids. The kit read them as its editor's own calls and refused what the guide shows, such as `node.add`.
- The summary of a design says what is in it (`2 pages, 40 layers`). It was the size of the picture.
- The editor reads the Chinese and Korean fonts once a design has such text, not each time a design
  opens: 5.9 MB less to load for a design without it, 2 MB less for one with Chinese.

## 0.2.8

- A picture an agent placed is there the next time the design is opened: the headless kit has no host
  that keeps the pictures, so the `.kdesign` it saves carries them (`assets/<sha256>`), a design
  opened from such a file saves as one again, and an agent's draft travels with its pictures.
  Before, the file only named them, and the picture was gone after a restart.
- Every `fix` `design_check` gives an agent is a step `design_run` takes as it is; most named commands
  only the person's editor has. A finding only the person can repair (a prototype flow, a variable, an
  unused style) has no `fix`, nor has a missing picture when no editor is open: the editor may have it.
- `edit.replace` replaces in the layers `ids` names only, and its `count` is how many matches it
  replaced; it replaced on the whole page and answered 0.
- The Export section shows the size an export setting has: 1x and 512w showed as 1h and 512h. It takes
  512h too.
- Korean text shows on the canvas and in what an agent draws: the package carries Nanum Gothic (2 MB),
  used for what the other fonts cannot draw. Every syllable was a box. Chinese and Japanese text looks
  as before. The font picker offers it as NanumGothic.
- Simplified Chinese text shows in the pictures an agent makes: the headless kit carries the editor's
  Chinese font (4 MB). A character its Japanese fonts do not have was a box.
- Undo is offered while the pen draws the first path of a session, whose anchors it takes back.
- `node.set` with a `frame` of a place alone (`x`, `y`) no longer fixes the size of a text or a frame
  that sizes itself.
- A `.kdesign` whose content is a host's snapshot (it has a `version`) is refused as damaged.
- A `design_run` that fails after a change puts the editor state back on the design it opens again:
  the answer no longer ends with "could not be put back".
- What a refused command names instead is a thing to use, or "nothing" with the reason, and only
  commands an agent is offered.
- An agent's `comment.add` says that the thread goes at `anchor`, which it requires; `instance.add` and
  `image.place` say what `frame` gives.
- `design_check` and `design_inspect` list a stored value the schema does not allow as the warning
  `design.invalid-value`, with its object, what is stored and what is expected; the file still opens
  and saves the same bytes. A tool call with an argument the tool does not have is refused.

## 0.2.7

- Comments follow the one permission rule by the person's role (KitCommon CM-C12): the editor sets
  the role (`setCommentRole`); one who may edit deletes any message or thread and moves any thread
  (until now only a message's author deleted it, and only the thread's author the thread), one who
  may only comment only their own messages and a thread whose every message is theirs, one who may
  only view changes nothing. `comment.move` takes `author`.
- A comment keeps the people its text mentions (`mentions`, `kdm.CommentMentions`, KitCommon
  CM-C13): `comment.add`, `comment.reply` and `comment.edit` take and check them, `comment.list`
  gives them back, and the `Comment` type declares the field.
- The engine reconciles the comments part the host stored (`reconcileComments`, Kit UI protocol
  UI-R8): a design file holds its comments, so the part is a mirror and only gives back the
  authors' and mentioned people's user ids, by message id, as one `system` change labelled
  `comments`. A message from a file without ids (`m<index>`) is not matched.

## 0.2.6

- Changes since 0.2.5.

## 0.2.5

- Changes since 0.2.4.

## 0.2.4

- The manifest declares KHP 202612. The document format is unchanged.

## 0.2.3

- Creating a layer with properties through node.add is one undo step. Invalid properties leave the document and undo history unchanged.

## 0.2.2

- The editor uses Kition SDK 0.2.2. Agents use the same commands and data types in the editor and in headless sessions.

## 0.2.0

- Version 0.2.0: Kition's vocabulary unification is an incompatible change, so every Kition
  package moves from 0.1.x to 0.2.0 together. Protocol and format versions stay 1.
- The person's view of a design is kept by the host (capability `view-state`), never in the file:
  the page shown, the camera and the comment threads they read; opened again, the design shows that
  page with that camera, and a thread with a message since reads unread. Missing fonts (fonts are
  not in the file) opens itself when a design names a font the editor lacks. The schema's unused
  `Design` derived values (`history`, `versionIds`, `snapshots`, `branches`) are gone.
- A `.fig` or `.sketch` file opens as an import and is never edited in place: its File menu offers
  Save as Kition design, which writes the design as a `.kdesign` beside it (engine extra
  `nativeFile`) and asks the host to open that file in this tab. Exporting to `.fig` stays an
  export.
- The `.kdesign` file is the shared native container: a stored `mimetype`
  (`application/vnd.kition.design+zip`) first, then `meta.json` (`format: "kition.design"`) and
  `content.json`; entries this build does not know are written back by every save. Files of the old
  layout (`kdm/` entries, `images/`, `library/document.json`) are refused as damaged. The samples
  are rewritten in the new layout with the same content.
- Images are references to the host's assets: an `Image` object is `{ key, asset:
  "kition-asset:<sha256>", mime, size }` and no replica, change, `.kdesign` or published library
  holds image bytes (no `images/` or `library/images/` entries). The editor keeps every image in
  the host's asset store and hands the engine the bytes it lacks (engine `assets`, `assetBytes`,
  `wantedAssets`, `addAsset`); an image placed, pasted, dropped or chosen as a fill is kept first,
  and refused with a notice where the host keeps no assets. The blob bundles (`blobs`,
  `blobsSince`, `addBlobs`) are empty. An image no layer uses is no longer listed. A published
  library's snapshot is `library/content.json`, KDM content of its own.
- A person who may only comment on a read-only design can comment: `kit.json` declares
  `collaboration.comments.commands` (add, reply, edit, react, resolve, move, delete), and comment
  threads are free-standing `CommentThread` objects (no `Design.comments` list), so a commenter's
  change touches only comment objects. Who has read a thread is each person's own state, kept with
  their view of the document, never in the file or the replica.
- Live editing plans its leases from what an edit's trial run would write: variable collections
  and modes, images, library links and copies, the library store's layers and every document
  setting (`settings/<key>`) are leased like layers; an edit that writes what no lease names is
  refused with a notice instead of running unleased. A drag, vector edit mode, a rename box and a
  value scrub reconfirm their leases before they write, and a lost one drops the edit and says so.
- The editor follows the kit frame redesign: an edit saves itself (autosave, not in a read-only
  document); every menu row has an icon and the rows of one menu differ (`menus/commandIcons.ts`);
  the toolbar's Draw and Design modes no longer share the Pencil's and the Frame tool's icons; the
  right panel loses its always-disabled Share button and its people menu (Present moves into the
  Design and Prototype tab row); File no longer lists a second Rename (it named the design inside
  the file, which nothing shows; `file.rename` stays for agents); the export formats and the File
  rows' ellipses are translated in Chinese; a frame's status badge that does not fit over its
  frame shows as a dot in the status colour instead of covering the next frame's name.
- One export command, `file.export`: `format` (png, jpg, webp, svg, pdf, xml, fig) is required
  unless a path's extension or the layers' export settings name it; `pages` exports frames by
  number, `perObject` writes one file per layer (with `exportSettings` or `assets`, by each layer's
  export settings), `quality` (jpg) and `background` (png, jpg, webp) are new, and a parameter that
  does not apply to the chosen format is refused. `file.exportSvg`, `file.exportFramesPdf` and
  `file.exportLayers` are gone. `kit.json` lists every format `file.export` writes.
- Comment commands: `comment.goto` replaces `comment.open` and `comment.zoom` (`ids`),
  `comment.previous` replaces `comment.next`'s `dir`, `comment.add` without `body` opens a new
  comment in the editor, and the parameters are `body` (was `text`) and `comment` (was `reply`).
- KitCommon 1.0 (`kit.json` declares `"common": "1.0"`):
  - Comments: `comment.list` answers `{threads: [{id, anchor, resolved, comments: [{id, author,
    name?, body, created, edited?}]}]}`; an anchor is `{ids, page, point}` in the commands and in
    the replica; `comment.add` takes `body` and `anchor` (default: the first selected layer),
    `comment.move` takes `anchor`, and `comment` names a comment by its id. The author is the
    host's (`author`, `name`): the kit's default author "You" and `pref.userName` are gone.
    `view.comments` takes `value`.
  - `edit.find` and `edit.replace` (`text`, `replacement`, `matchCase`, `wholeWord`, `backward`,
    `all`; answer `{count, current}`) replace `edit.findReplace`.
  - `file.inspect` and `file.properties` (facts and the file's name; `set` changes it).
  - `file.export`: every parameter names its formats (`Formats: …`), and the PDF print options
    are refused with another format.
  - The editor uses the frame's export dialog (its own is gone; the Design and Dev panels export
    through `file.export`), comments panel (Tessera's markers and thread by each pin), find bar,
    status bar with the zoom control (the right panel's zoom menu is gone), properties dialog and
    File menu. Focus is gone from the frame: View ▸ Show/Hide UI hides the panels itself.

## 0.1.0

First public version.
