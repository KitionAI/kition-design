/** Puts a plan on a page of the open design, and reads the words of a page back to arrange them another way. */
import { detailOf, type Detail } from '../design/details'
import { designOf, pageOf, type Design, type Layer, type Page } from '../design/model'
import type { OpenDesign, Step } from '../openDesign'
import { activePage } from '../view/add'
import { sizeOfPlan } from './drafts'
import { arrangementOf, kindOf, type Kind } from './kinds'
import { LOOKS, PAINTS, paintsOf, type Look } from './looks'
import { composing, ownColors, type Brand, type Picture, type Plan } from './plan'
import { wordsOnPage, type Words } from './words'

export type Language = 'en' | 'zh'

/** What a page came out with: the words that are seen, and how many layers it has. */
type Seen = { shown: Words | null; layers: number }
/** What was put on a page here: all its words, what of them is seen, and whether the person's own work went for it. */
type Put = { words: Words; seen: Promise<Seen>; kind: Kind; own: boolean }
const puts = new WeakMap<object, Map<string, Put>>()
const putsOf = ({ doc }: OpenDesign): Map<string, Put> => {
  const there = puts.get(doc) ?? new Map<string, Put>()
  puts.set(doc, there)
  return there
}

const every = (layers: readonly Layer[]): Layer[] => layers.flatMap((layer) => [layer, ...every(layer.layers)])
const same = (one: unknown, other: unknown): boolean => JSON.stringify(one) === JSON.stringify(other)

/** The brand colors of the design as the colors of a look; `null` when it lacks one of them. */
export function brandOf(design: Design): Brand | null {
  const paints = paintsOf(design)
  return paints && (Object.fromEntries(PAINTS.map((paint) => [paint, design.swatches.find(({ id }) => id === paints[paint])?.color.rgb ?? '#000000'])) as Brand)
}

/** The colors that a new design has to take: those of the other pages, when they use the brand. `null`: any. */
export function boundColors({ design }: OpenDesign, page: Page | null): Brand | null {
  const others = design.pages.some(({ id, source, layers }) => id !== page?.id && (!page || source !== page.id) && layers.length > 0)
  return others ? brandOf(design) : null
}

export const keeping = (plan: Plan, colors: Brand | null): Plan => (colors ? { ...plan, keeps: colors } : plan)

/** The design as the engine has it now, before the editor has drawn it. */
async function seenOn({ query }: OpenDesign, page: string): Promise<Seen> {
  const told = await query<Record<string, unknown>>('file.inspect', {})
  const there = told && pageOf(designOf(told), page)
  return there ? { shown: saidBy(await textsOf(query, there)), layers: every(there.layers).length } : { shown: null, layers: 0 }
}

/**
 * Puts `plan` on a page in place of all that is on it, or on a new page. Its page; `null` when the design refused.
 * The other pages keep their colors, and lend them to this one, unless it `recolors` the design.
 */
export async function putPlan(openDesign: OpenDesign, given: Plan, on: Page | null, language: Language, name: string, recolors = false): Promise<string | null> {
  const { design, view, steps: run } = openDesign
  const own = on !== null && on.layers.length > 0 && !(await isAsPut(openDesign, on))
  const plan = recolors ? given : keeping(given, boundColors(openDesign, on))
  const size = sizeOfPlan(plan)
  const steps: Step[] = []
  if (!on) {
    const at = design.pages.findIndex(({ id }) => id === activePage(openDesign)?.id)
    steps.push({ command: 'page.insert', params: { ...size, name, index: at + 1 } })
  } else if (!same(on.size, size)) steps.push({ command: 'page.set', params: { id: on.id, ...size } })
  steps.push(composing(plan, on?.id ?? '$0', language))
  const answers = await run(steps)
  const page = on?.id ?? answers?.[0]?.id
  if (!answers || typeof page !== 'string') return null
  putsOf(openDesign).set(page, { words: plan.words, seen: seenOn(openDesign, page), kind: plan.kind, own })
  view.set({ page, selected: [], editing: null })
  return page
}

async function textsOf(query: OpenDesign['query'], page: Page): Promise<Detail[]> {
  const texts = every(page.layers).filter(({ kind, hidden }) => kind === 'text' && !hidden)
  return (await Promise.all(texts.map(({ id }) => detailOf(query, id)))).filter((one) => one !== null)
}

const saidBy = (texts: readonly Detail[]): Words | null => wordsOnPage(texts.map(({ name, text, drawn }) => ({ name, text: text ?? drawn.text ?? '', fontSize: drawn.fontSize ?? 0 })))

export type Read = { words: Words; kind: Kind; picture?: Picture; texts: readonly Detail[] }

/** What a page says, to arrange it another way; `null` when it says nothing. `as` may change its texts first. */
export async function readPage(openDesign: OpenDesign, page: Page, as: (texts: readonly Detail[]) => readonly Detail[] = (texts) => texts): Promise<Read | null> {
  const texts = as(await textsOf(openDesign.query, page))
  const now = saidBy(texts)
  if (!now) return null
  const put = putsOf(openDesign).get(page.id)
  const words = { ...now }
  // An arrangement may have left some words out; they come back where the page still says what it was given.
  const shown = (await put?.seen)?.shown
  if (put && shown) {
    const { words: all } = put
    for (const role of ['title', 'kicker', 'subtitle', 'details', 'action', 'figure', 'brand'] as const) if (same(now[role], shown[role]) && all[role] !== undefined) Object.assign(words, { [role]: all[role] })
  }
  const image = every(page.layers).find(({ kind, hidden }) => kind === 'image' && !hidden)
  const detail = image ? await openDesign.query<{ asset?: unknown }>('layer.get', { id: image.id }) : null
  return { words, kind: put?.kind ?? kindOf(page.size), texts, ...(detail?.asset ? { picture: { asset: detail.asset } } : {}) }
}

/** Whether a page is still as a design that was put on it here, with nothing of the person's own in it. */
async function isAsPut(openDesign: OpenDesign, page: Page): Promise<boolean> {
  const put = putsOf(openDesign).get(page.id)
  if (!put || put.own) return false
  const { shown, layers } = await put.seen
  return layers === every(page.layers).length && same(saidBy(await textsOf(openDesign.query, page)), shown)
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

/** The look a page has now, for its letters; the first one for a page that has none. */
export function lookNow({ design }: OpenDesign, texts: readonly Detail[]): Look {
  const colors = brandOf(design)
  const [largest] = [...texts].sort((one, other) => (other.drawn.fontSize ?? 0) - (one.drawn.fontSize ?? 0))
  const { fontFamily, fontWeight } = largest?.drawn ?? {}
  const alike = LOOKS.find(({ faces }) => [faces.display.latin, faces.display.wide].some((face) => face.fontFamily === fontFamily && (fontWeight === undefined || face.fontWeight === fontWeight)))
  return LOOKS.find((one) => colors && same(one.colors, colors)) ?? alike ?? LOOKS[0]!
}

/** What gives a page the colors of a look, and with it every page that has the brand colors. */
export const wearing = ({ id }: Page, look: Look, language: Language): Step => ({ command: 'page.recolor', params: { id, ...(look.own ? { colors: ownColors(look) } : { look: look.id }), language } })

/** The size a design of `plan` has here: the page's own where its arrangement is made for such pages. */
export function sizedFor(plan: Plan, page: Page | null | undefined): Plan {
  if (!page) return plan
  const kinds = arrangementOf(plan.arrangement)?.kinds ?? []
  const kind = kindOf(page.size)
  const fits = kinds.includes(kind) && (plan.kind === kind || (plan.kind !== 'logo' && plan.kind !== 'card'))
  return fits ? { ...plan, size: page.size } : plan
}
