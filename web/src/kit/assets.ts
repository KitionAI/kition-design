/**
 * The design's images in the host's asset store (Kit UI protocol section 7k, `asset.put` and
 * `asset.get`; the kit asset standard). The KDM state, its changes and the `.kdesign` file name an
 * image `kition-asset:<sha256>` and never hold its bytes: the host keeps them (on the person's
 * machine in the workspace's `.kition/objects/`, on Kition One in its object store).
 *
 * - An image placed, pasted, dropped or chosen as a fill is kept in the host's store first
 *   ([`keepImage`]), and refused with the person's notice where the host keeps no assets
 *   ([`ImagesUnavailable`]): the bytes never go into the file instead (K1, K4).
 * - Every image the design names is kept in the host's store once ([`DesignAssets.sync`]), so one
 *   an import brought (a `.fig` with its images) reaches other people and later sessions too.
 * - A file written for another tab (Save as Kition design) waits for all of them, and is not
 *   written without one ([`keepImages`]).
 * - The engine draws images itself, so it is handed the bytes of those it names and lacks (a
 *   collaborator's image, a design opened from its file), read from the host (`wantedAssets`, then
 *   `addAsset`; not an edit) (K2).
 *
 * The host and the engine come in as plain functions, so this module runs without a browser.
 */

/** The host's asset services, as the SDK offers them (`hostKeepsAssets`, `putAsset`, `getAsset`). */
export type AssetStore = {
  keeps(): boolean
  put(bytes: Uint8Array, mime: string, name?: string): Promise<string | null>
  get(ref: string): Promise<{ bytes: ArrayBuffer; mime: string } | null>
}

/** The engine's asset members. */
export type AssetEngine = {
  /** `[{asset, mime}]`: every image the design names (`asset` its reference). */
  assets(): Promise<Array<{ asset: string; mime: string }>>
  /** The bytes of one, when the engine holds them (else empty). */
  bytes(ref: string): Promise<Uint8Array>
  /** The references of the images it names and lacks. */
  wanted(): Promise<string[]>
  /** Hands it an image's bytes; answers whether what it shows changed. */
  give(ref: string, bytes: Uint8Array): Promise<boolean>
}

/** An image refused because the host keeps no assets; its message is the person's notice. */
export class ImagesUnavailable extends Error {
  constructor(message: string) {
    super(message)
    this.name = 'ImagesUnavailable'
  }
}

/** The image types the editor names by their first bytes. */
export function imageMime(bytes: Uint8Array): string {
  const starts = (...head: number[]) => head.every((byte, i) => bytes[i] === byte)
  if (starts(0x1a, 0x45, 0xdf, 0xa3)) return 'video/webm'
  if (String.fromCharCode(...bytes.subarray(4, 8)) === 'ftyp') return String.fromCharCode(...bytes.subarray(8, 12)) === 'qt  ' ? 'video/quicktime' : 'video/mp4'
  if (starts(0x89, 0x50, 0x4e, 0x47)) return 'image/png'
  if (starts(0xff, 0xd8)) return 'image/jpeg'
  if (starts(0x47, 0x49, 0x46, 0x38)) return 'image/gif'
  if (starts(0x52, 0x49, 0x46, 0x46) && bytes[8] === 0x57 && bytes[9] === 0x45 && bytes[10] === 0x42 && bytes[11] === 0x50) return 'image/webp'
  return 'application/octet-stream'
}

/**
 * Keeps an image's bytes in the host's store before it is placed: answers its reference. Refused
 * with `unavailable` (the person's notice) where the host keeps no assets.
 */
export async function keepImage(store: AssetStore, bytes: Uint8Array, unavailable: string, name?: string): Promise<string> {
  if (!store.keeps()) throw new ImagesUnavailable(unavailable)
  if (bytes.byteLength === 0) throw new Error('the image is empty')
  const ref = await store.put(bytes, imageMime(bytes), name)
  if (!ref) throw new ImagesUnavailable(unavailable)
  return ref
}

/**
 * Keeps every image the design names in the host's store, for a file of it that is opened from
 * there. Fails with the host's reason when it refuses one, with `unavailable` where it keeps no
 * assets, and with `missing` when neither the engine nor the host has the bytes of one.
 */
export async function keepImages(store: AssetStore, engine: Pick<AssetEngine, 'assets' | 'bytes'>, notices: { unavailable: string; missing: string }): Promise<void> {
  for (const { asset: ref, mime } of await engine.assets()) {
    if (!store.keeps()) throw new ImagesUnavailable(notices.unavailable)
    const bytes = await engine.bytes(ref)
    const kept = bytes.byteLength ? (await store.put(bytes, mime)) === ref : (await store.get(ref)) !== null
    if (!kept) throw new Error(notices.missing)
  }
}

/**
 * Keeps the design's images in the host's store and hands the engine the ones it lacks. One `sync`
 * runs at a time; a call made meanwhile runs once more after it.
 */
export class DesignAssets {
  private readonly kept = new Set<string>()
  private running: Promise<boolean> | null = null
  private again = false
  private readonly store: AssetStore
  private readonly engine: AssetEngine

  constructor(store: AssetStore, engine: AssetEngine) {
    this.store = store
    this.engine = engine
  }

  /** Answers whether the engine took bytes (what it shows changed). */
  sync(): Promise<boolean> {
    if (this.running) {
      this.again = true
      return this.running
    }
    const run = async () => {
      let took = false
      do {
        this.again = false
        took = (await this.once()) || took
      } while (this.again)
      return took
    }
    this.running = run().finally(() => {
      this.running = null
    })
    return this.running
  }

  /** Marks `ref` as kept in the host's store already (an image kept before it was placed). */
  keptAlready(ref: string): void {
    this.kept.add(ref)
  }

  private async once(): Promise<boolean> {
    if (!this.store.keeps()) return false
    for (const { asset: ref, mime } of await this.engine.assets().catch(() => [])) {
      if (this.kept.has(ref)) continue
      const bytes = await this.engine.bytes(ref).catch(() => new Uint8Array())
      if (!bytes.byteLength) continue
      if ((await this.store.put(bytes, mime).catch(() => null)) === ref) this.kept.add(ref)
    }
    let took = false
    for (const ref of await this.engine.wanted().catch(() => [] as string[])) {
      const asset = await this.store.get(ref).catch(() => null)
      if (!asset) continue
      this.kept.add(ref)
      if (await this.engine.give(ref, new Uint8Array(asset.bytes)).catch(() => false)) took = true
    }
    return took
  }
}
