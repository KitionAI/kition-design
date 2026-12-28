/**
 * Parts of a text that look otherwise. The engine counts characters, a field of the page counts the units
 * of UTF-16: `🙂` is one of the first and two of the other.
 */

export type Look = { fontFamily?: string; fontWeight?: number; fontSize?: number; color?: { rgb: string; alpha?: number }; colorSwatch?: string; letterSpacing?: number }
export type Range = Look & { start: number; end: number }

export const lengthOf = (text: string): number => [...text].length
/** How many characters the first `units` units of `text` are. */
export const charsAt = (text: string, units: number): number => lengthOf(text.slice(0, units))
/** How many units the first `chars` characters of `text` are. */
export const unitsAt = (text: string, chars: number): number => [...text].slice(0, chars).join('').length

const looks = (range: Range): boolean => Object.keys(range).some((key) => key !== 'start' && key !== 'end')
const sameLook = ({ start: _s, end: _e, ...one }: Range, { start: _t, end: _f, ...other }: Range): boolean =>
  JSON.stringify(Object.entries(one).sort()) === JSON.stringify(Object.entries(other).sort())

/** In order, without what says nothing, neighbours that look alike as one. */
function settled(ranges: readonly Range[]): Range[] {
  const all: Range[] = []
  for (const range of ranges.filter((one) => one.end > one.start && looks(one)).sort((one, other) => one.start - other.start)) {
    const last = all.at(-1)
    if (last && last.end === range.start && sameLook(last, range)) all[all.length - 1] = { ...last, end: range.end }
    else all.push(range)
  }
  return all
}

/** The ranges of `before` in `after`, which was made of it by one edit: what is typed looks like what it was typed behind. */
export function carried(ranges: readonly Range[], before: string, after: string): Range[] {
  const [was, is] = [[...before], [...after]]
  const most = Math.min(was.length, is.length)
  let first = 0
  while (first < most && was[first] === is[first]) first += 1
  let last = 0
  while (last < most - first && was[was.length - 1 - last] === is[is.length - 1 - last]) last += 1
  const [cutEnd, more] = [was.length - last, is.length - was.length]
  const start = (at: number) => (at < first || (at === 0 && first === 0) ? at : at >= cutEnd ? at + more : cutEnd + more)
  const end = (at: number) => (at < first ? at : at >= cutEnd ? at + more : first)
  return settled(ranges.map((range) => ({ ...range, start: start(range.start), end: end(range.end) })))
}

/** The ranges once the characters from `from` to `to` look as `look` says; a value that is `undefined` is taken away there. */
export function painted(ranges: readonly Range[], [from, to]: readonly [number, number], look: Look): Range[] {
  const put = (range: Range): Range => {
    const next: Record<string, unknown> = { ...range, ...look }
    // A color of its own and one of the brand's stand for each other.
    if (look.color) delete next.colorSwatch
    if (look.colorSwatch) delete next.color
    for (const key of Object.keys(next)) if (next[key] === undefined) delete next[key]
    return next as Range
  }
  const all: Range[] = []
  let at = from
  for (const range of [...ranges].sort((one, other) => one.start - other.start)) {
    if (range.end <= from || range.start >= to) {
      all.push(range)
      continue
    }
    if (range.start > at) all.push(put({ start: at, end: range.start }))
    if (range.start < from) all.push({ ...range, end: from })
    all.push(put({ ...range, start: Math.max(from, range.start), end: Math.min(to, range.end) }))
    if (range.end > to) all.push({ ...range, start: to })
    at = Math.min(to, range.end)
  }
  if (at < to) all.push(put({ start: at, end: to }))
  return settled(all)
}

/** The ranges without these fields: the whole text is given them. */
export function without(ranges: readonly Range[], keys: readonly string[]): Range[] {
  return settled(ranges.map((range) => Object.fromEntries(Object.entries(range).filter(([key]) => !keys.includes(key))) as Range))
}

/** What the characters from `from` to `to` have of a field: `undefined` when some have it otherwise than others. */
export function common<K extends keyof Look>(ranges: readonly Range[], [from, to]: readonly [number, number], key: K, whole: Look[K]): Look[K] | undefined {
  const values = new Set<string>()
  let found: Look[K] | undefined
  const meet = (value: Look[K] | undefined) => {
    values.add(JSON.stringify(value ?? null))
    found = value
  }
  let at = from
  for (const range of ranges.filter((one) => one.end > from && one.start < Math.max(to, from + 1))) {
    if (range.start > at) meet(whole)
    meet(range[key] ?? whole)
    at = range.end
  }
  if (at < to || values.size === 0) meet(whole)
  return values.size === 1 ? found : undefined
}
