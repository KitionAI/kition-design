/**
 * The design's pictures and the host's asset store (`asset.put`, `asset.get`): the design names a
 * picture's file, the host keeps it, and the engine is handed those it lacks. None of this is an edit.
 */
import { useEffect, useRef, useState } from 'react'
import { getAsset, hostKeepsAssets, putAsset, putAssetRef, type HostConnection, type KitEngine } from '@kition/base/editor'

type Held = { ref: string; mime: string; name?: string }

export class PictureAssets {
  /** What the host has already. */
  private readonly kept = new Set<string>()
  /** What the host does not have either. */
  private readonly refused = new Set<string>()
  private running: Promise<boolean> | null = null
  private again = false

  constructor(
    private readonly host: HostConnection,
    private readonly doc: KitEngine,
  ) {}

  /** Whether the host keeps pictures: where it does not, none can be added. */
  get keeps(): boolean {
    return hostKeepsAssets(this.host)
  }

  /** Has the host keep a picture and the engine read it. Its reference; `null` when the host keeps none. */
  async take(name: string, mime: string, bytes: Uint8Array): Promise<object | null> {
    if (!hostKeepsAssets(this.host)) return null
    const asset = await putAssetRef(this.host, bytes, mime, name)
    if (!asset) return null
    this.kept.add(asset.asset)
    await this.doc.invoke('giveAsset', asset.asset, bytes)
    return asset
  }

  /** Has the host keep what only the design's file brought, and hands the engine what it lacks. Whether it got any. */
  sync(): Promise<boolean> {
    if (this.running) {
      this.again = true
      return this.running
    }
    const run = async () => {
      let got = false
      do {
        this.again = false
        got = (await this.once()) || got
      } while (this.again)
      return got
    }
    this.running = run().finally(() => {
      this.running = null
    })
    return this.running
  }

  private async once(): Promise<boolean> {
    const { doc, host, kept, refused } = this
    if (!hostKeepsAssets(host)) return false
    for (const { ref, mime, name } of JSON.parse(await doc.invoke<string>('heldAssets')) as Held[]) {
      if (kept.has(ref)) continue
      const bytes = await doc.invoke<Uint8Array>('assetBytes', ref)
      if (bytes.byteLength && (await putAsset(host, bytes, mime, name).catch(() => null)) === ref) kept.add(ref)
    }
    let got = false
    for (const ref of JSON.parse(await doc.invoke<string>('missingAssets')) as string[]) {
      if (refused.has(ref)) continue
      const asset = await getAsset(host, ref).catch(() => null)
      const taken = asset ? await doc.invoke('giveAsset', ref, new Uint8Array(asset.bytes)).then(() => true, () => false) : false
      if (taken) kept.add(ref)
      else refused.add(ref)
      got ||= taken
    }
    return got
  }
}

/** Keeps the design's pictures and the host's in step; `onGot` once the engine was handed one. */
export function useAssets(host: HostConnection, doc: KitEngine | null, named: string, onGot: () => void): PictureAssets | null {
  const [assets, setAssets] = useState<PictureAssets | null>(null)
  const got = useRef(onGot)
  got.current = onGot
  useEffect(() => setAssets(doc ? new PictureAssets(host, doc) : null), [doc, host])
  useEffect(() => {
    if (!assets) return
    // A design that was closed meanwhile answers no more.
    void assets.sync().then((any) => any && got.current(), () => undefined)
  }, [assets, named])
  return assets
}
