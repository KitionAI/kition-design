/** Many designs of the same words: what a person looks through. No model is asked for them. */
import type { Picture } from './board'
import type { Plan } from './build'
import { arrangementsFor, KINDS, type Kind } from './kinds'
import { LOOKS, type Look } from './looks'
import { marksFor } from './arrangements/logos'
import type { Words } from './words'
import type { Size } from '../design/model'

export type Wish = {
  kind: Kind
  words: Words
  size?: Size
  /** Arrangements and looks to begin with. */
  picks?: readonly { arrangement: string; look: Look }[]
  /** Marks a logo may have, the best first; without them those that fit `about`. */
  marks?: readonly string[]
  about?: string
  /** The one look all of them have. */
  look?: Look
  picture?: Picture
}

/** A number that is the same for the same words. */
const seedOf = (text: string): number => [...text].reduce((sum, letter) => (sum * 31 + (letter.codePointAt(0) ?? 0)) % 9973, 7)

/** `count` designs after the first `from`: another arrangement each time, and another look. */
export function variations({ kind, words, size, picks = [], marks, about = '', look, picture }: Wish, from: number, count: number): Plan[] {
  const ways = arrangementsFor(kind, words, picture !== undefined)
  if (!ways.length) return []
  const seed = seedOf(words.title)
  const drawn = marks?.length ? marks : marksFor(`${about} ${words.subtitle ?? ''}`).slice(0, 6).map(({ id }) => id)
  const base = { kind, words, ...(size ? { size } : {}), ...(picture ? { picture } : {}) }
  const first = picks.filter(({ arrangement }) => ways.some(({ id }) => id === arrangement))
  const taken = new Set(first.map((pick) => `${pick.arrangement} ${pick.look.id}`))
  const plans: Plan[] = first.map((pick, at) => ({ ...base, ...pick, ...(kind === 'logo' ? { mark: drawn[at % drawn.length] ?? '' } : {}) }))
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

export const isKind = (value: unknown): value is Kind => (KINDS as readonly unknown[]).includes(value)
