/** What a design says, apart from how it looks: every arrangement takes the same words. */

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
export const ROLE_NAMES: Readonly<Record<'en' | 'zh', Readonly<Record<Role, string>>>> = {
  en: { title: 'Title', kicker: 'Small heading', subtitle: 'Subtitle', detail: 'Detail', action: 'Action', figure: 'Number', brand: 'From' },
  zh: { title: '标题', kicker: '小标题', subtitle: '副标题', detail: '要点', action: '行动', figure: '数字', brand: '署名' },
}

/** The count before a point: words of the arrangement, not of the person. */
export const COUNT_NAMES = { en: 'Count number', zh: '序号字' } as const
const COUNTS: ReadonlySet<string> = new Set(Object.values(COUNT_NAMES))

const ROLES = new Map(Object.values(ROLE_NAMES).flatMap((names) => Object.entries(names).map(([role, name]) => [name, role as Role])))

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
    if (details.length) words.details = details.slice(0, MOST.details)
    return words
  }
  const [largest, next, ...rest] = [...said].sort((one, other) => other.fontSize - one.fontSize)
  if (!largest) return null
  const inOrder = said.filter((one) => rest.includes(one)).map(({ text }) => text)
  return { title: largest.text, ...(next ? { subtitle: next.text } : {}), ...(inOrder.length ? { details: inOrder.slice(0, MOST.details) } : {}) }
}
