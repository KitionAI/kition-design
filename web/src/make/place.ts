/** Puts a plan on a page of the open design, and reads the words of a page back to arrange them another way. */
import { detailOf, type Detail } from '../design/details'
import { pageOf, type Layer, type Page } from '../design/model'
import type { OpenDesign, Step } from '../openDesign'
import { activePage } from '../view/add'
import type { Picture } from './board'
import { stepsFor, type Plan } from './build'
import { sizeOfPlan } from './drafts'
import { arrangementOf, kindOf, type Kind } from './kinds'
import { LOOKS, PAINTS, PAINT_NAMES, paintsOf, sound, wearing, type Colors, type Look, type Paint } from './looks'
import { wordsOnPage, type Words } from './words'

export type Language = 'en' | 'zh'

/** What was put on a page here: all its words, those that are seen, how many layers it came to, and whether the person's own work is in it. */
type Put = { words: Words; shown: Words | null; layers: number; kind: Kind; own: boolean }
const puts = new WeakMap<object, Map<string, Put>>()
const putsOf = ({ doc }: OpenDesign): Map<string, Put> => {
  const there = puts.get(doc) ?? new Map<string, Put>()
  puts.set(doc, there)
  return there
}

const every = (layers: readonly Layer[]): Layer[] => layers.flatMap((layer) => [layer, ...every(layer.layers)])
const same = (one: unknown, other: unknown): boolean => JSON.stringify(one) === JSON.stringify(other)

/** The brand colors of the design as the colors of a look. */
export function colorsOf({ swatches }: OpenDesign['design'], paints: Readonly<Record<Paint, string>>): Colors {
  return Object.fromEntries(PAINTS.map((paint) => [paint, swatches.find(({ id }) => id === paints[paint])?.color.rgb ?? '#000000'])) as Colors
}

/** The colors that a new design has to take: those of the other pages, when they use the brand. `null`: any. */
export function boundColors({ design }: OpenDesign, page: Page | null): Colors | null {
  const paints = paintsOf(design)
  const others = design.pages.some(({ id, source, layers }) => id !== page?.id && (!page || source !== page.id) && layers.length > 0)
  return paints && others ? colorsOf(design, paints) : null
}

export const withColors = (plan: Plan, colors: Colors | null): Plan => (colors ? { ...plan, look: { ...plan.look, colors } } : plan)

/**
 * Puts `plan` on a page in place of all that is on it, or on a new page. Its page; `null` when the design refused.
 * The other pages keep their colors, and lend them to this one, unless it `recolors` the design.
 */
export async function putPlan(openDesign: OpenDesign, given: Plan, on: Page | null, language: Language, name: string, recolors = false): Promise<string | null> {
  const { design, view, steps: run } = openDesign
  const own = on !== null && on.layers.length > 0 && !(await isAsPut(openDesign, on))
  const bound = recolors ? null : boundColors(openDesign, on)
  const plan = withColors(given, bound)
  const size = sizeOfPlan(plan)
  // The pages of other sizes are made anew from what is put here.
  const followers = on ? design.pages.filter(({ source }) => source === on.id) : []
  const steps: Step[] = []
  if (!on) {
    const at = design.pages.findIndex(({ id }) => id === activePage(openDesign)?.id)
    steps.push({ command: 'page.insert', params: { ...size, name, index: at + 1 } })
  } else if (!same(on.size, size)) steps.push({ command: 'page.set', params: { id: on.id, ...size } })
  const drawn = stepsFor(plan, { page: on?.id ?? '$0', size, language, paints: paintsOf(design), keepColors: bound !== null, replaces: [...followers, ...(on?.layers ?? [])].map(({ id }) => id), before: steps.length })
  if (!drawn.length) return null
  steps.push(...drawn)
  if (on) for (const { size: other, name: called } of followers) steps.push({ command: 'page.adapt', params: { id: on.id, ...other, name: called } })
  const answers = await run(steps)
  const page = on?.id ?? answers?.[0]?.id
  if (!answers || typeof page !== 'string') return null
  const texts = drawn.filter(({ command }) => command === 'text.add').map(({ params }) => ({ name: String(params.name), text: String(params.text), fontSize: Number(params.fontSize) }))
  putsOf(openDesign).set(page, { words: plan.words, shown: wordsOnPage(texts), layers: drawn.filter(({ command }) => /^(text|shape|image|frame|code)\.add$/.test(command)).length, kind: plan.kind, own })
  view.set({ page, selected: [], editing: null })
  return page
}

async function textsOf({ query }: OpenDesign, page: Page): Promise<Detail[]> {
  const texts = every(page.layers).filter(({ kind, hidden }) => kind === 'text' && !hidden)
  return (await Promise.all(texts.map(({ id }) => detailOf(query, id)))).filter((one) => one !== null)
}

const saidBy = (texts: readonly Detail[]): Words | null => wordsOnPage(texts.map(({ name, text, drawn }) => ({ name, text: text ?? drawn.text ?? '', fontSize: drawn.fontSize ?? 0 })))

export type Read = { words: Words; kind: Kind; picture?: Picture; texts: readonly Detail[] }

/** What a page says, to arrange it another way; `null` when it says nothing. `as` may change its texts first. */
export async function readPage(openDesign: OpenDesign, page: Page, as: (texts: readonly Detail[]) => readonly Detail[] = (texts) => texts): Promise<Read | null> {
  const texts = as(await textsOf(openDesign, page))
  const now = saidBy(texts)
  if (!now) return null
  const put = putsOf(openDesign).get(page.id)
  const words = { ...now }
  // An arrangement may have left some words out; they come back where the page still says what it was given.
  if (put?.shown) {
    const { shown, words: all } = put
    for (const role of ['title', 'kicker', 'subtitle', 'details', 'action', 'figure', 'brand'] as const) if (same(now[role], shown[role]) && all[role] !== undefined) Object.assign(words, { [role]: all[role] })
  }
  const image = every(page.layers).find(({ kind, hidden }) => kind === 'image' && !hidden)
  const detail = image ? await openDesign.query<{ asset?: unknown }>('layer.get', { id: image.id }) : null
  return { words, kind: put?.kind ?? kindOf(page.size), texts, ...(detail?.asset ? { picture: { asset: detail.asset } } : {}) }
}

/** Whether a page is still as a design that was put on it here, with nothing of the person's own in it. */
async function isAsPut(openDesign: OpenDesign, page: Page): Promise<boolean> {
  const put = putsOf(openDesign).get(page.id)
  return put !== undefined && !put.own && put.layers === every(page.layers).length && same(saidBy(await textsOf(openDesign, page)), put.shown)
}

/**
 * The page a new design goes on: the one that is worked on when nothing would be lost there, because it is empty,
 * or still as a design that was put here. `null`: on a new one.
 */
export async function roomFor(openDesign: OpenDesign): Promise<Page | null> {
  const page = activePage(openDesign)
  if (!page) return null
  if (!page.layers.length || !openDesign.morePages) return page
  return (await isAsPut(openDesign, page)) ? page : null
}

/** A page that follows another is arranged where that one is. */
export const leading = ({ design }: OpenDesign, page: Page): Page => pageOf(design, page.source ?? null) ?? page

/** The look a page has now, for its letters and colors; the first one for a page that has none. */
export function lookNow({ design }: OpenDesign, texts: readonly Detail[]): Look {
  const paints = paintsOf(design)
  const family = [...texts].sort((one, other) => (other.drawn.fontSize ?? 0) - (one.drawn.fontSize ?? 0))[0]?.drawn.fontFamily
  const weight = [...texts].sort((one, other) => (other.drawn.fontSize ?? 0) - (one.drawn.fontSize ?? 0))[0]?.drawn.fontWeight
  const colors = paints ? colorsOf(design, paints) : null
  const alike = LOOKS.filter(({ faces }) => [faces.display.latin, faces.display.wide].some((face) => face.fontFamily === family && (weight === undefined || face.fontWeight === weight)))
  const look = LOOKS.find((one) => colors && same(one.colors, colors)) ?? alike[0] ?? LOOKS[0]!
  return colors ? { ...look, colors } : look
}

/**
 * What gives a page the colors of a look. A page made here has them by their names; on another one the largest
 * words take the main color, the others that of words, and the page its background.
 */
export async function wearSteps(openDesign: OpenDesign, page: Page, look: Look): Promise<Step[]> {
  const { design, language } = openDesign
  const paints = paintsOf(design)
  if (paints) {
    const colors = wearing(look.colors, colorsOf(design, paints))
    return PAINTS.map((paint) => ({ command: 'swatch.set', params: { id: paints[paint], color: { rgb: colors[paint] } } }))
  }
  const colors = sound(look.colors)
  const texts = await textsOf(openDesign, page)
  const largest = Math.max(0, ...texts.map(({ drawn }) => drawn.fontSize ?? 0))
  const ids = Object.fromEntries(PAINTS.map((paint, at) => [paint, `$${at}`])) as Record<Paint, string>
  const shapes = every(page.layers).filter(({ kind }) => kind === 'shape')
  return [
    ...PAINTS.map((paint) => ({ command: 'swatch.add', params: { name: PAINT_NAMES[language][paint], color: { rgb: colors[paint] } } })),
    { command: 'page.set', params: { id: page.id, fillSwatch: ids.paper } },
    ...shapes.map(({ id }, at) => ({ command: 'layer.set', params: { ids: [id], fillSwatch: at % 2 ? ids.accent : ids.soft } })),
    ...texts.map(({ id, drawn }) => ({ command: 'text.set', params: { id, colorSwatch: drawn.fontSize === largest ? ids.main : ids.ink } })),
  ]
}

/** The size a design of `plan` has here: the page's own where its arrangement is made for such pages. */
export function sizedFor(plan: Plan, page: Page | null | undefined): Plan {
  if (!page) return plan
  const kinds = arrangementOf(plan.arrangement)?.kinds ?? []
  const kind = kindOf(page.size)
  const fits = kinds.includes(kind) && (plan.kind === kind || (plan.kind !== 'logo' && plan.kind !== 'card'))
  return fits ? { ...plan, size: page.size } : plan
}
