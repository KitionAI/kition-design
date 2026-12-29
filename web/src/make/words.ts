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

/** What a layer with these words is called; the words are found again by it, in either language. */
export const ROLE_NAMES: Readonly<Record<'en' | 'zh', Readonly<Record<Role, string>>>> = names.roles

/** The count before a point: words of the arrangement, not of the person. */
const COUNTS: ReadonlySet<string> = new Set(Object.values(names.count))

const ROLES = new Map(Object.values(ROLE_NAMES).flatMap((names) => Object.entries(names).map(([role, name]) => [name, role as Role])))

/** The most facts that are taken: more would not be read, and would not fit. */
const MOST_DETAILS = 6

/** The words of a page that was arranged here, by what its texts are called; those of any other page, by how large they are. */
export function wordsOnPage(texts: readonly { name: string; text: string; fontSize: number }[]): Words | null {
  const said = texts.filter(({ name, text }) => text.trim() && !COUNTS.has(name))
  if (!said.length) return null
  const byRole = (role: Role) => said.filter(({ name }) => ROLES.get(name.replace(/ \d+$/, '')) === role).map(({ text }) => text)
  // An arrangement may set the title in two layers, each with lines of it.
  const title = byRole('title').join('\n')
  if (title) {
    const words: Words = { title }
    for (const role of ['kicker', 'subtitle', 'action', 'figure', 'brand'] as const) {
      const [text] = byRole(role)
      if (text) words[role] = text
    }
    const details = [...byRole('detail'), ...said.filter(({ name }) => !ROLES.has(name.replace(/ \d+$/, ''))).map(({ text }) => text)]
    if (details.length) words.details = details.slice(0, MOST_DETAILS)
    return words
  }
  const [largest, next, ...rest] = [...said].sort((one, other) => other.fontSize - one.fontSize)
  if (!largest) return null
  const inOrder = said.filter((one) => rest.includes(one)).map(({ text }) => text)
  return { title: largest.text, ...(next ? { subtitle: next.text } : {}), ...(inOrder.length ? { details: inOrder.slice(0, MOST_DETAILS) } : {}) }
}
