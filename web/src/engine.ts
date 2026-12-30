import type { KitEngineInfo, KitModuleManifest } from '@kition/base/editor'
import { designOf, type Design } from './design/model'

/** The engine, from this package's own folder. */
export function engineManifest(): KitModuleManifest {
  return {
    kitId: 'kit.design',
    base: new URL('./engine/', document.baseURI).href,
    module: 'kition_design_kit',
    documentClass: 'DesignDocument',
  }
}

/** The design in the engine's `inspect`. */
export const describe = ({ inspected, revision }: KitEngineInfo): Design => ({ ...designOf(inspected as Readonly<Record<string, unknown>>), revision })
