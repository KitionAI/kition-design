/**
 * The host's asset store for the design's images (`kit/assets.ts`): the SDK's `putAsset` and
 * `getAsset` over the editor's host connection.
 */
import { getAsset, hostKeepsAssets, putAsset, type HostConnection } from '@kition/sdk/editor'
import { toast } from '@kition/tessera/ui'
import { keepImage, keepImages, type AssetEngine, type AssetStore } from './assets'
import type { DesignKit } from './context'
import { own } from '../menus/strings'

/** The host's asset services as an `AssetStore`. */
export function hostAssetStore(host: HostConnection): AssetStore {
  return { keeps: () => hostKeepsAssets(host), put: (bytes, mime, name) => putAsset(host, bytes, mime, name), get: (ref) => getAsset(host, ref) }
}

/** The engine's asset members, through the open document's `invoke`. */
export function designAssetEngine(invoke: <R>(method: string, ...args: unknown[]) => Promise<R>): AssetEngine {
  return {
    assets: async () => JSON.parse(await invoke<string>('assets')) as Array<{ asset: string; mime: string }>,
    bytes: (ref) => invoke<Uint8Array>('assetBytes', ref),
    wanted: async () => JSON.parse(await invoke<string>('wantedAssets')) as string[],
    give: (ref, bytes) => invoke<boolean>('addAsset', ref, bytes),
  }
}

/** Keeps every image the design names in the host's store, for the file written of it (`keepImages`). */
export function keepDesignImages(designKit: Pick<DesignKit, 'editor' | 'invoke' | 'strings'>): Promise<void> {
  const notices = { unavailable: own(designKit, 'asset.notKept'), missing: own(designKit, 'asset.missing') }
  return keepImages(hostAssetStore(designKit.editor.host), designAssetEngine(designKit.invoke), notices)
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
