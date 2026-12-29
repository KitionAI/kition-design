/** Looks: five colors that go together and the letters for them, from the engine's own list. A look becomes the brand of the design. */
import looks from '../../../crates/engine/model/data/looks.json'
import names from '../../../crates/engine/model/data/names.json'
import type { Design } from '../design/model'

/** What a color is for. `paper` is behind, `ink` is for words, `main` and `accent` carry the design, `soft` is a quiet area. */
export const PAINTS = ['paper', 'ink', 'main', 'accent', 'soft'] as const
export type Paint = (typeof PAINTS)[number]
/** Without `soft` the engine takes one between `paper` and `main`. */
export type Colors = Readonly<Record<Exclude<Paint, 'soft'>, string> & { soft?: string }>

export type Face = { fontFamily: string; fontWeight: number }
/** `wide` is for Chinese, the other for Latin letters. */
export type Faces = { display: { latin: Face; wide: Face }; text: { latin: Face; wide: Face } }

/** `own`: with colors no look has. */
export type Look = { id: string; name: { en: string; zh: string }; about: string; colors: Colors; faces: Faces; own?: true }

export const LOOKS: readonly Look[] = looks

export const lookOf = (id: unknown): Look | undefined => LOOKS.find((one) => one.id === id)

const isColor = (value: unknown): value is string => typeof value === 'string' && /^#[0-9a-f]{6}$/i.test(value)

/** A look with colors of its own, from a model's answer; `null` when they are no colors. The engine makes them readable. */
export function lookWith(base: Look, told: unknown): Look | null {
  if (typeof told !== 'object' || told === null) return null
  const { paper, ink, main, accent, soft } = told as Record<string, unknown>
  if (!isColor(paper) || !isColor(ink) || !isColor(main) || !isColor(accent)) return null
  return { ...base, own: true, colors: { paper, ink, main, accent, ...(isColor(soft) ? { soft } : {}) } }
}

const isWide = (text: string): boolean => /[\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]/.test(text)
export const displayFor = ({ faces }: Look, text: string): Face => (isWide(text) ? faces.display.wide : faces.display.latin)
export const textFor = ({ faces }: Look, text: string): Face => (isWide(text) ? faces.text.wide : faces.text.latin)

/** What the brand colors of a look are called in a design; they are found again by it, in either language. */
export const PAINT_NAMES: Readonly<Record<'en' | 'zh', Readonly<Record<Paint, string>>>> = names.paints

/** The brand colors of a design that has a look already; `null` when it lacks one of them. */
export function paintsOf(design: Pick<Design, 'swatches'>): Readonly<Record<Paint, string>> | null {
  const found = PAINTS.map((paint) => [paint, design.swatches.find(({ name }) => name === PAINT_NAMES.en[paint] || name === PAINT_NAMES.zh[paint])?.id] as const)
  return found.every(([, id]) => id) ? (Object.fromEntries(found) as Record<Paint, string>) : null
}
