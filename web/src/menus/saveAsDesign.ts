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
  /** Keeps every image the design names in the host's store; fails, with the reason, when it cannot keep one. */
  keepImages: () => Promise<void>
  /** Writes `bytes` at `path` (or a free name beside it); answers the path written. */
  write: (path: string, bytes: Uint8Array) => Promise<string>
  /** Asks the host to open `path` (workspace path, leading `/`) in this tab. */
  open: (path: string) => Promise<unknown>
}

/**
 * Writes the native file the engine gives (`bytes`) beside the imported one and opens it in this
 * tab. The file names its images and holds none, so it is written once the host keeps them all.
 * Answers the path written.
 */
export async function saveAsDesign(host: SaveAsHost, bytes: Uint8Array): Promise<string> {
  await host.keepImages()
  const written = await host.write(designPath(host.path), bytes)
  await host.open(`/${written.replace(/^\/+/, '')}`).catch(() => undefined)
  return written
}
