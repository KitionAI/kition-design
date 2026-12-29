/** Marks for logos: plain figures in 100 × 100, from the engine's own list. */
import marks from '../../../crates/engine/model/data/marks.json'

/** Each part has a color of the look; `hole` is the color of what is behind the mark. */
export type MarkPaint = 'main' | 'accent' | 'hole'
export type MarkPart = { d: string; paint: MarkPaint; turn?: number }
/** `about`: words a person or a model finds it by. */
export type Mark = { id: string; name: { en: string; zh: string }; about: { en: string; zh: string }; parts: readonly MarkPart[] }

export const MARKS = marks as readonly Mark[]

export const markOf = (id: unknown): Mark | undefined => MARKS.find((one) => one.id === id)

/** The marks for what a person says a name is about, the fitting ones first. */
export function marksFor(said: string): readonly Mark[] {
  const words = said.toLowerCase().split(/[^\p{L}]+/u).filter(Boolean)
  const fits = ({ about: { en, zh } }: Mark) => words.filter((one) => en.split(', ').some((word) => word === one || (one.length > 3 && word.startsWith(one)))).length + zh.split(' ').filter((word) => word && said.includes(word)).length
  return MARKS.map((mark, at) => ({ mark, at, fit: fits(mark) })).sort((one, other) => other.fit - one.fit || one.at - other.at).map(({ mark }) => mark)
}
