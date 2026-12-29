/** The files of the design's pictures as the page shows them: an address for each, made of the engine's bytes. */
import type { KitEngine } from '@kition/base/editor'

/** How the engine names a picture in the SVG of a layer. */
const NAMED = /kition-asset:[0-9a-zA-Z:_-]+/g
/** Nothing to see, while its bytes are on their way. */
const NOTHING = 'data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw=='

/** The media type of a picture file, by its first bytes; none for another file. */
export function typeOf(bytes: Uint8Array): string | null {
  const starts = (...first: number[]) => first.every((byte, at) => bytes[at] === byte)
  if (starts(0x89, 0x50, 0x4e, 0x47)) return 'image/png'
  if (starts(0xff, 0xd8, 0xff)) return 'image/jpeg'
  if (starts(0x47, 0x49, 0x46, 0x38)) return 'image/gif'
  return starts(0x52, 0x49, 0x46, 0x46) && bytes[8] === 0x57 && bytes[9] === 0x45 ? 'image/webp' : null
}

export class Pictures {
  private readonly urls = new Map<string, string | null>()
  private readonly listeners = new Set<() => void>()
  /** Another number once an address is there. */
  private version = 0

  constructor(private readonly doc: KitEngine) {}

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }
  readonly now = () => this.version

  /** `svg` with the addresses of its pictures. Asks for those that are not here yet. */
  shown(svg: string): string {
    return svg.replace(NAMED, (ref) => {
      const url = this.urls.get(ref)
      if (url === undefined) void this.fetch(ref)
      return url ?? NOTHING
    })
  }

  /** Asks once more for those that were not there. */
  again(): void {
    this.version += 1
    for (const listener of [...this.listeners]) listener()
  }

  private async fetch(ref: string): Promise<void> {
    this.urls.set(ref, null)
    const bytes = await this.doc.invoke<Uint8Array>('assetBytes', ref).catch(() => null)
    if (!bytes?.byteLength) {
      this.urls.delete(ref)
      return
    }
    this.urls.set(ref, URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: typeOf(bytes) ?? '' })))
    this.again()
  }

  dispose(): void {
    for (const url of this.urls.values()) if (url) URL.revokeObjectURL(url)
    this.urls.clear()
  }
}
