/**
 * The host's asset store for the design's images (`kit/assets.ts`): the SDK's `putAsset` and
 * `getAsset` over the editor's host connection.
 */
import { getAsset, hostKeepsAssets, putAsset, type HostConnection } from '@kition/sdk/editor'
import { toast } from '@kition/tessera/ui'
import { keepImage, type AssetStore } from './assets'
import { own } from '../menus/strings'

/** The host's asset services as an `AssetStore`. */
export function hostAssetStore(host: HostConnection): AssetStore {
  return { keeps: () => hostKeepsAssets(host), put: (bytes, mime, name) => putAsset(host, bytes, mime, name), get: (ref) => getAsset(host, ref) }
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
