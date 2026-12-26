/**
 * Save as Kition design (G5): a `.fig` or `.sketch` file opens as an import, never edited in place.
 * Its File menu offers this row, which writes the design as a `.kdesign` beside it through the host
 * and asks the host to open that file in this tab, where the person goes on (the imported file stays
 * as it was). Exporting to `.fig` stays an export (File ▸ Export).
 */

/** The extensions that open as an import (`kit.json` `formats` `design-import`, role `view`). */
export const IMPORTED = ['fig', 'sketch'] as const

/** The row's command: the editor's own (`kit:` row). */
export const SAVE_AS_DESIGN = 'file.saveAsDesign'

/** Whether the document at `path` is an imported file (not the kit's own format). */
export function isImported(path: string) {
  const ext = path.slice(path.lastIndexOf('.') + 1).toLowerCase()
  return path.includes('.') && (IMPORTED as readonly string[]).includes(ext)
}

/** The `.kdesign` path beside `path` (same folder, same name). */
export function designPath(path: string) {
  const folder = path.includes('/') ? path.slice(0, path.lastIndexOf('/') + 1) : ''
  const leaf = path.slice(folder.length)
  const base = leaf.includes('.') ? leaf.slice(0, leaf.lastIndexOf('.')) : leaf
  return `${folder}${base || 'Untitled'}.kdesign`
}

/** The host side of saving: write the file, then open it in this tab. */
export type SaveAsHost = {
  path: string
  /** Writes `bytes` at `path` (or a free name beside it); answers the path written. */
  write: (path: string, bytes: Uint8Array) => Promise<string>
  /** Asks the host to open `path` (workspace path, leading `/`) in this tab. */
  open: (path: string) => Promise<unknown>
}

/**
 * Writes the native file the engine gives (`bytes`) beside the imported one and opens it in this
 * tab. Answers the path written.
 */
export async function saveAsDesign(host: SaveAsHost, bytes: Uint8Array): Promise<string> {
  const written = await host.write(designPath(host.path), bytes)
  await host.open(`/${written.replace(/^\/+/, '')}`).catch(() => undefined)
  return written
}

/** An image the engine lists of the design (`kit/assets.ts`). */
type Image = { asset: string; mime: string }

/** The engine's document open now, and the file it was opened from. */
export type OpenDesign<Doc> = { doc: Doc; path: string }

type Engine = { invoke: <R>(method: string, ...args: unknown[]) => Promise<R> }

/** Saving the imported design that is open. */
export type SaveImported<Doc extends Engine> = Omit<SaveAsHost, 'path'> & {
  /** The design open at the moment it is asked, or null. */
  design: () => OpenDesign<Doc> | null
  /** The person's notice when the design kept changing while it was read. */
  changed: string
  /** Keeps `images`, all that the file names, in the host's store; fails, with the reason, when it cannot keep one. */
  keepImages: (doc: Doc, images: Image[]) => Promise<void>
}

/**
 * Saves the imported design as a `.kdesign` beside it and opens that file in this tab. The file
 * names its images and holds none, so it is written once the host keeps them all. Answers the path
 * written.
 */
export async function saveImported<Doc extends Engine>(host: SaveImported<Doc>): Promise<string> {
  const { doc, path, bytes, images } = await nativeFile(host.design, host.changed)
  await host.keepImages(doc, images)
  return saveAsDesign({ path, write: host.write, open: host.open }, bytes)
}

/**
 * The design's native file and the images it names, both of one document at one version. A design
 * that changed between the two is read again once, then refused with `changed`.
 */
async function nativeFile<Doc extends Engine>(open: () => OpenDesign<Doc> | null, changed: string): Promise<OpenDesign<Doc> & { bytes: Uint8Array; images: Image[] }> {
  for (let attempt = 0; attempt < 2; attempt += 1) {
    const design = open()
    if (!design) throw new Error('no document is open')
    const { doc, path } = design
    const isOpen = () => {
      const now = open()
      return now?.doc === doc && now.path === path
    }
    try {
      const version = await doc.invoke<Uint8Array>('version')
      const bytes = await doc.invoke<Uint8Array>('nativeFile')
      const images = JSON.parse(await doc.invoke<string>('assets')) as Image[]
      if (sameBytes(version, await doc.invoke<Uint8Array>('version')) && isOpen()) {
        if (!bytes.byteLength) throw new Error('the design was not written')
        return { doc, path, bytes, images }
      }
    } catch (error) {
      // A document that was closed meanwhile no longer answers.
      if (isOpen()) throw error
    }
  }
  throw new Error(changed)
}

const sameBytes = (a: Uint8Array, b: Uint8Array) => a.length === b.length && a.every((byte, index) => byte === b[index])
