/** Puts a plan on a page of the open design, and reads the words of a page back to arrange them another way. */
import { detailOf, type Detail } from '../design/details'
import { pageOf, type Design, type Layer, type Page } from '../design/model'
import type { OpenDesign, Step } from '../openDesign'
import type { Answer } from '../view/live'
import { activePage } from '../view/add'
import { sizeOfPlan } from './drafts'
import { arrangementOf, kindOf, type Kind } from './kinds'
import { LOOKS, PAINTS, paintsOf, type Look } from './looks'
import { arranging, composing, ownColors, type Brand, type Picture, type Plan } from './plan'
import type { Words } from './words'

export type Language = 'en' | 'zh'

/** What the engine says a page is made of (`pageMade`). */
export type Made = {
  /** Whether a new design may take its place: it is empty, or still as a design that was put on it left it. */
  free: boolean
  /** Whether it was made of words here: it is arranged another way where it is, and what was added to it stays. */
  composed: boolean
  /** Another text when anything on the page, or on another size of it, is otherwise. */
  print: string
  words?: Words
  picture?: unknown
}

/** `wanted`: other texts by the ids of their layers, `null` for one that goes; `words` are then as they are wanted. */
export const madeOf = ({ doc }: OpenDesign, page: Page, wanted: Readonly<Record<string, string | null>> = {}): Promise<Made | null> =>
  doc.invoke<string>('pageMade', page.id, JSON.stringify(wanted)).then(
    (told) => JSON.parse(told) as Made,
    () => null,
  )

/** What kind of design was put on a page here: its size does not say so of a logo. */
const kinds = new WeakMap<object, Map<string, Kind>>()
const kindsOf = ({ doc }: OpenDesign): Map<string, Kind> => {
  const there = kinds.get(doc) ?? new Map<string, Kind>()
  kinds.set(doc, there)
  return there
}

/** The layers that are seen: one in a hidden frame is not, whatever it says of itself. */
const seenIn = (layers: readonly Layer[]): Layer[] => layers.filter(({ hidden }) => !hidden).flatMap((layer) => [layer, ...seenIn(layer.layers)])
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

/** Where a design came out, and what the person has to know of it. */
export type Placed = {
  page: string
  /** It is on a page of its own: the other has work on it. */
  isNew: boolean
  /** The members of its words that it has no room for. */
  leftOut: readonly string[]
  /** Whether another size of the page was worked on, and follows it no more. */
  apart: boolean
}

const strings = (told: unknown): string[] => (Array.isArray(told) ? told.filter((one): one is string => typeof one === 'string') : [])

function placed(openDesign: OpenDesign, answer: Answer | undefined, on: Page | null, kind: Kind): Placed | null {
  if (typeof answer?.id !== 'string') return null
  const { id: page } = answer
  kindsOf(openDesign).set(page, kind)
  openDesign.view.set({ page, selected: [], editing: null })
  return { page, isNew: page !== on?.id, leftOut: strings(answer.leftOut), apart: strings(answer.kept).some((id) => id.startsWith('page:')) }
}

/**
 * Puts `plan` on a page there is room on (`roomFor`), or on a new one; `null` when the design refused. The other
 * pages keep their colors, and lend them to this one, unless it `recolors` the design. `instead`: the person gave up
 * what is on the page, which goes first, as the design was at this revision; of one that is another by now nothing goes.
 */
export async function putPlan(openDesign: OpenDesign, given: Plan, on: Page | null, language: Language, name: string, { recolors = false, instead }: { recolors?: boolean; instead?: number } = {}): Promise<Placed | null> {
  const { design, steps: run } = openDesign
  const plan = recolors ? given : keeping(given, boundColors(openDesign, on))
  const size = sizeOfPlan(plan)
  const steps: Step[] = []
  if (!on) {
    const at = design.pages.findIndex(({ id }) => id === activePage(openDesign)?.id)
    steps.push({ command: 'page.insert', params: { ...size, name, index: at + 1 } })
  } else if (instead !== undefined) steps.push({ command: 'edit.delete', params: { ids: on.layers.map(({ id }) => id) } })
  steps.push(composing(plan, on?.id ?? '$0', language, size))
  return placed(openDesign, (await run(steps, instead))?.at(-1), on, plan.kind)
}

/**
 * Arranges what a page says as `plan` does, after `first`. A page that was made here is arranged where it is, with
 * all that was added to it; the words of any other go on a new page, and it stays as it is.
 */
export async function arrange(openDesign: OpenDesign, plan: Plan, page: Page, language: Language, first: readonly Step[] = []): Promise<Placed | null> {
  const answers = await openDesign.steps([...first, arranging(plan, page.id, language)])
  return placed(openDesign, answers?.at(-1), page, plan.kind)
}

const textsOf = async (query: OpenDesign['query'], page: Page): Promise<Detail[]> =>
  (await Promise.all(seenIn(page.layers).filter(({ kind }) => kind === 'text').map(({ id }) => detailOf(query, id)))).filter((one) => one !== null)

export type Read = { made: Made; words: Words; kind: Kind; picture?: Picture; texts: readonly Detail[] }

/** What a page says, to arrange it another way; `null` when it says nothing. */
export async function readPage(openDesign: OpenDesign, page: Page): Promise<Read | null> {
  const [made, texts] = await Promise.all([madeOf(openDesign, page), textsOf(openDesign.query, page)])
  if (!made?.words) return null
  return { made, words: made.words, kind: kindsOf(openDesign).get(page.id) ?? kindOf(page.size), texts, ...(made.picture ? { picture: { asset: made.picture } } : {}) }
}

/** The page a new design goes on: the one that is worked on when nothing would be lost there; `null`: none there is. */
export async function roomFor(openDesign: OpenDesign): Promise<Page | null> {
  const page = activePage(openDesign)
  // One that is another size of a page is made with that one.
  if (!page || (page.source && page.layers.length)) return null
  return (await madeOf(openDesign, page))?.free ? page : null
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
