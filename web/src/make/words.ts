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
