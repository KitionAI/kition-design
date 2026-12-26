/**
 * The host's asset store for the design's images (`kit/assets.ts`): the SDK's `putAsset` and
 * `getAsset` over the editor's host connection.
 */
import { getAsset, hostKeepsAssets, putAsset, type HostConnection, type KitEngine } from '@kition/sdk/editor'
import { toast } from '@kition/tessera/ui'
import { DesignAssets, keepImage, type AssetStore, type DesignImage } from './assets'
import { own } from '../menus/strings'

/** The host's asset services as an `AssetStore`. */
export function hostAssetStore(host: HostConnection): AssetStore {
  return { keeps: () => hostKeepsAssets(host), put: (bytes, mime, name) => putAsset(host, bytes, mime, name), get: (ref) => getAsset(host, ref) }
}

const documents = new WeakMap<object, DesignAssets>()

/**
 * The images of the engine's document `doc` in the host's store. One for all who ask, so what the
 * background kept, or is sending, a save does not send again.
 */
export function documentAssets(host: HostConnection, doc: Pick<KitEngine, 'invoke'>): DesignAssets {
  let assets = documents.get(doc)
  if (!assets) {
    assets = new DesignAssets(hostAssetStore(host), {
      assets: async () => JSON.parse(await doc.invoke<string>('assets')) as DesignImage[],
      bytes: (ref) => doc.invoke<Uint8Array>('assetBytes', ref),
      wanted: async () => JSON.parse(await doc.invoke<string>('wantedAssets')) as string[],
      give: (ref, bytes) => doc.invoke<boolean>('addAsset', ref, bytes),
    })
    documents.set(doc, assets)
  }
  return assets
}

/**
 * Keeps an image the person is about to place in the host's store first (K1): answers whether it
 * may be placed. Where the host keeps no assets it is refused with a notice (K4), never written
 * into the file instead.
 */
export async function keepPlacedImage(designKit: { editor: { host: HostConnection }; strings: { locale: string } }, bytes: Uint8Array, name?: string): Promise<boolean> {
  try {
    await keepImage(hostAssetStore(designKit.editor.host), bytes, own(designKit, 'asset.unavailable'), name)
    return true
  } catch (error) {
    toast.info(error instanceof Error ? error.message : String(error))
    return false
  }
}
