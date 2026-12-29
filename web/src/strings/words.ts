/** The words of one part of the editor. */
import type { Catalog } from '@kition/base/editor'

/** Its strings by key, and the engine's names it shows by their English. */
export type Words = { en: Catalog; zh: Catalog; names?: Readonly<Record<string, string>> }

/** The words of a part, each in every language: one that is missing in Chinese does not compile. */
export const words = <Key extends string>(part: { en: Readonly<Record<Key, string>>; zh: Readonly<Record<NoInfer<Key>, string>>; names?: Readonly<Record<string, string>> }): Words => part
