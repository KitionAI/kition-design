/** What a design says, apart from how it looks: every arrangement takes the same words. */
import names from '../../../crates/engine/model/data/names.json'

export type Words = {
  title: string
  /** A small line over the title: what it is, or for whom. */
  kicker?: string
  subtitle?: string
  /** Facts, each a line of its own: a date, a place, a point. */
  details?: readonly string[]
  /** What to do: "Book a seat". */
  action?: string
  /** A price or a number that is the message: `¥99`, `50%`. */
  figure?: string
  /** Who it is from. */
  brand?: string
}

export type Role = 'title' | 'kicker' | 'subtitle' | 'detail' | 'action' | 'figure' | 'brand'

/** What a layer with these words is called; the engine finds the words again by it, in either language. */
export const ROLE_NAMES: Readonly<Record<'en' | 'zh', Readonly<Record<Role, string>>>> = names.roles

/** What a member of the words is called, as `leftOut` names it. */
export const memberName = (member: string, language: 'en' | 'zh'): string => ROLE_NAMES[language][(member === 'details' ? 'detail' : member) as Role] ?? member

/** The most of each that is taken: more would not be read, and would not fit. */
export const MOST = { title: 60, kicker: 40, subtitle: 120, detail: 80, action: 30, figure: 12, brand: 40, details: 6 } as const

const cut = (value: unknown, most: number): string | undefined => {
  if (typeof value !== 'string' && typeof value !== 'number') return undefined
  const text = String(value).replace(/\r\n?/g, '\n').replace(/[\u0000-\u0009\u000b-\u001f]/g, ' ').trim()
  return text ? [...text].slice(0, most).join('') : undefined
}

/** Words from outside, such as a model's answer: what is no text is left out, what is too long is cut. `null` without a title. */
export function wordsOf(told: unknown): Words | null {
  if (typeof told !== 'object' || told === null) return null
  const from = told as Record<string, unknown>
  const title = cut(from.title, MOST.title)
  if (!title) return null
  const details = (Array.isArray(from.details) ? from.details : []).flatMap((one) => cut(one, MOST.detail)?.replace(/\n/g, ' ') ?? []).slice(0, MOST.details)
  const words: Words = { title }
  for (const role of ['kicker', 'subtitle', 'action', 'figure', 'brand'] as const) {
    const text = cut(from[role], MOST[role])
    if (text) words[role] = role === 'subtitle' ? text : text.replace(/\n/g, ' ')
  }
  if (details.length) words.details = details
  return words
}
