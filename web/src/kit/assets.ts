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
 * - A file written for another tab (Save as Kition design) waits for all it names, and is not
 *   written without one ([`DesignAssets.keepAll`]); what was sent, or is on its way, is not sent
 *   again for it.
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

/** An image as the engine lists it: its reference and its type. */
export type DesignImage = { asset: string; mime: string }

/** The engine's asset members. */
export type AssetEngine = {
  /** Every image the design names. */
  assets(): Promise<DesignImage[]>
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
 * Keeps the design's images in the host's store and hands the engine the ones it lacks. One `sync`
 * runs at a time; a call made meanwhile runs once more after it.
 */
export class DesignAssets {
  private readonly kept = new Set<string>()
  /** The images on their way to the host's store. */
  private readonly sending = new Map<string, Promise<boolean>>()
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

  /**
   * Keeps `images` in the host's store, for a file that names them and is opened from there. Fails
   * when the host does not have one: with its reason when it refused it, with `unavailable` where
   * it keeps no assets, and with `missing` when the engine lacks the bytes too.
   */
  async keepAll(images: DesignImage[], notices: { unavailable: string; missing: string }): Promise<void> {
    for (const { asset: ref, mime } of images) {
      if (this.kept.has(ref)) continue
      const keeps = this.store.keeps()
      if (keeps && (await this.send(ref, mime))) continue
      if (await this.holds(ref)) continue
      throw keeps ? new Error(notices.missing) : new ImagesUnavailable(notices.unavailable)
    }
  }

  /** Sends an image to the host's store, once for all who ask meanwhile: whether the host has it. */
  private send(ref: string, mime: string): Promise<boolean> {
    let sending = this.sending.get(ref)
    if (!sending) {
      sending = this.upload(ref, mime).finally(() => this.sending.delete(ref))
      this.sending.set(ref, sending)
    }
    return sending
  }

  private async upload(ref: string, mime: string): Promise<boolean> {
    const bytes = await this.engine.bytes(ref)
    if (!bytes.byteLength) return false
    try {
      if ((await this.store.put(bytes, mime)) !== ref) return false
    } catch (refusal) {
      // A host that takes no more may have this one.
      if (!(await this.holds(ref))) throw refusal
    }
    this.kept.add(ref)
    return true
  }

  /** Whether the host's store has the image. */
  private async holds(ref: string): Promise<boolean> {
    if ((await this.store.get(ref).catch(() => null)) === null) return false
    this.kept.add(ref)
    return true
  }

  private async once(): Promise<boolean> {
    if (!this.store.keeps()) return false
    for (const { asset: ref, mime } of await this.engine.assets().catch(() => [])) {
      if (this.kept.has(ref)) continue
      await this.send(ref, mime).catch(() => false)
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
