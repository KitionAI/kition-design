/** Many designs of the same words: what a person looks through. */
import { arrangementsFor, type Kind } from './kinds'
import { LOOKS, type Look } from './looks'
import { marksFor } from './marks'
import type { Picture, Plan } from './plan'
import type { Words } from './words'
import type { Size } from '../design/model'

export type Wish = {
  kind: Kind
  words: Words
  size?: Size
  /** What it is about, which chooses the marks of a logo. */
  about?: string
  /** The one look all of them have. */
  look?: Look
  picture?: Picture
}

/** A number that is the same for the same words. */
const seedOf = (text: string): number => [...text].reduce((sum, letter) => (sum * 31 + (letter.codePointAt(0) ?? 0)) % 9973, 7)

/** `count` designs after the first `from`: another arrangement each time, and another look. */
export function variations({ kind, words, size, about = '', look, picture }: Wish, from: number, count: number): Plan[] {
  const ways = arrangementsFor(kind, words, picture !== undefined)
  if (!ways.length) return []
  const seed = seedOf(words.title)
  const drawn = marksFor(`${about} ${words.subtitle ?? ''}`).slice(0, 6).map(({ id }) => id)
  const base = { kind, words, ...(size ? { size } : {}), ...(picture ? { picture } : {}) }
  const taken = new Set<string>()
  const plans: Plan[] = []
  // Every arrangement once before any comes again, and never the look before it.
  for (let at = 0; plans.length < from + count && at < ways.length * LOOKS.length; at += 1) {
    const way = ways[(seed + at) % ways.length]
    const round = Math.floor(at / ways.length)
    const its = look ?? LOOKS[(seed * 5 + at * 5 + round) % LOOKS.length]
    if (!way || !its || taken.has(`${way.id} ${its.id}`)) continue
    taken.add(`${way.id} ${its.id}`)
    plans.push({ ...base, arrangement: way.id, look: its, ...(kind === 'logo' ? { mark: drawn[(at + round) % drawn.length] ?? '' } : {}) })
  }
  return plans.slice(from, from + count)
}
