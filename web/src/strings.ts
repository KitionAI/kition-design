import type { Catalog } from '@kition/base/editor'
import { MAKE } from './strings/make'
import { PANELS } from './strings/panels'
import { SHELL } from './strings/shell'
import type { Words } from './strings/words'

const PARTS: readonly Words[] = [SHELL, PANELS, MAKE]
const all = (language: 'en' | 'zh') => Object.assign({}, ...PARTS.map((part) => part[language])) as Catalog

/** The editor's own strings (`en-US` is required; others fall back to it). */
export const CATALOGS: Record<string, Catalog> = { 'en-US': all('en'), 'zh-CN': all('zh') }

const ZH = Object.assign({}, ...PARTS.map((part) => part.names ?? {})) as Readonly<Record<string, string>>

/** The engine's English titles and menu names in the language of `locale`. */
export function phrasesFor(locale: string): (english: string) => string {
  const table = locale.split('-')[0] === 'zh' ? ZH : {}
  return (english) => table[english] ?? english
}
