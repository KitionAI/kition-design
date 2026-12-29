/** What the person asked the model for and what came of it, kept while the panels come and go. */
import type { OpenDesign, Step } from '../openDesign'
import { activePage } from '../view/add'
import { createStore, type Store } from '../view/store'
import { askForPicture, askToEdit, askToMake, isEmpty, type Refusal } from './ask'
import { KIND_SIZES, kindOf, type Kind } from './kinds'
import { arrange, brandOf, keeping, leading, lookNow, madeOf, putPlan, readPage, wearing, type Placed } from './place'
import type { Picture } from './plan'
import type { Wish } from './vary'
import type { Words } from './words'
import type { Size } from '../design/model'

export type Making = {
  text: string
  /** A new design, or another look or words for the page. */
  mode: 'new' | 'change'
  kind: Kind | null
  /** Whether a picture is drawn for the design. */
  pictured: boolean
  busy: 'making' | 'drawing' | 'changing' | null
  refusal: Refusal | null
  wish: Wish | null
  /** How many of the designs are seen. */
  shown: number
  /** Another number for every request: an answer that comes too late is not taken. */
  request: number
}

/** How many designs are shown at once. */
export const AT_ONCE = 4

export const createMaking = (): Store<Making> => createStore<Making>({ text: '', mode: 'new', kind: null, pictured: false, busy: null, refusal: null, wish: null, shown: AT_ONCE, request: 0 })

export const bytesAsPicture = async ({ assets }: OpenDesign, name: string, mime: string, bytes: Uint8Array, inText: (bytes: Uint8Array) => string): Promise<Picture> => {
  const asset = await assets?.take(name, mime, bytes).catch(() => null)
  return asset ? { asset } : { data: inText(bytes), mimeType: mime }
}

/** The size of a design of a kind here: that of the page, where the person has chosen one that suits it. */
function sizeFor({ design }: OpenDesign, page: { size: Size } | undefined, kind: Kind): Size {
  const usual = KIND_SIZES[kind]
  if (!page || kind === 'logo' || kind === 'card') return usual
  const untouched = design.pages.length < 2 && page.size.width === KIND_SIZES.poster.width && page.size.height === KIND_SIZES.poster.height
  return !untouched && kindOf(page.size) === kind ? page.size : usual
}

/** Has designs made from what the person said. The page is not touched: they pick one. */
export async function makeNew(openDesign: OpenDesign, inText: (bytes: Uint8Array) => string): Promise<void> {
  const { host, making, t } = openDesign
  const { text, kind, pictured, request: before } = making.get()
  const said = text.trim()
  if (!said) return
  const request = before + 1
  const late = () => making.get().request !== request
  making.set({ busy: 'making', refusal: null, wish: null, shown: AT_ONCE, request })
  const answer = await askToMake(host, said, kind)
  if (late()) return
  if (!answer.ok) return making.set({ busy: null, refusal: answer })
  const { value } = answer
  const size = sizeFor(openDesign, activePage(openDesign), value.kind)
  const wish: Wish = { kind: value.kind, words: value.words, picks: value.picks, marks: value.marks, about: said, size }
  if (!pictured || value.kind === 'logo' || value.kind === 'card') return making.set({ busy: null, wish })
  making.set({ busy: 'drawing' })
  const drawn = await askForPicture(host, value.picture || said, size)
  if (late()) return
  // Without the picture the words are still good.
  if (!drawn.ok) return making.set({ busy: null, wish, refusal: drawn })
  const picture = await bytesAsPicture(openDesign, t('panel.picture'), drawn.value.mime, drawn.value.bytes, inText)
  if (!late()) making.set({ busy: null, wish: { ...wish, picks: [], picture } })
}

const plain = (text: string): string => text.split(/\s+/).join(' ').trim()

/** The words of a page as the model wants them, by the texts they are taken from; `null` when none are left. */
function editedWords(words: Words, texts: readonly { text: string; wanted: string | null }[]): Words | null {
  const wanted = new Map(texts.map((one) => [plain(one.text), one.wanted]))
  const now = (text: string | undefined): string | undefined => {
    const its = text === undefined ? undefined : wanted.get(plain(text))
    return its === undefined ? text : (its ?? undefined)
  }
  const { title, subtitle, details = [], ...others } = words
  const left = { title: now(title), subtitle: now(subtitle), details: details.flatMap((one) => now(one) ?? []) }
  const first = left.title ?? left.subtitle ?? left.details.shift()
  if (!first) return null
  const edited: Words = { title: first, ...(left.title && left.subtitle ? { subtitle: left.subtitle } : {}), ...(left.details.length ? { details: left.details } : {}) }
  for (const role of ['kicker', 'action', 'figure', 'brand'] as const) {
    const text = now(others[role])
    if (text) edited[role] = text
  }
  return edited
}

/**
 * Changes the page as the person said: all of it as one step to undo, or nothing. Where that came out; `null` when
 * nothing was changed. `giveUp` asks whether a page may be replaced where the design cannot have another.
 */
export async function changePage(openDesign: OpenDesign, latest: () => OpenDesign, giveUp: () => Promise<boolean>): Promise<Placed | null> {
  const { host, making, language } = openDesign
  const { text, request: before } = making.get()
  const [said, active] = [text.trim(), activePage(openDesign)]
  if (!said || !active) return null
  const page = leading(openDesign, active)
  const request = before + 1
  making.set({ busy: 'changing', refusal: null, request })
  const done = (refusal: Refusal | null = null): null => {
    if (making.get().request === request) making.set({ busy: null, refusal })
    return null
  }
  const nothing: Refusal = { reason: 'nothing', message: '' }
  const read = await readPage(openDesign, page)
  if (!read) return done(nothing)
  const look = lookNow(openDesign, read.texts)
  const told = read.texts.map(({ id, name, text: words, drawn }) => ({ id, name, text: words ?? drawn.text ?? '', size: drawn.fontSize ?? 0 }))
  const answer = await askToEdit(host, said, told, read.kind, read.words, read.picture !== undefined, brandOf(openDesign.design) ?? look.colors, look)
  if (making.get().request !== request) return null
  if (!answer.ok) return done(answer)
  const edits = answer.value
  if (isEmpty(edits)) return done(nothing)
  // The answer is to the page as it was asked about. What was done on it since is not written over.
  const now = latest()
  const there = now.design.pages.find(({ id }) => id === page.id)
  if (!there || (await madeOf(now, there))?.print !== read.made.print) return done({ reason: 'meanwhile', message: '' })

  const changed = new Map(edits.texts.map(({ id, text: words }) => [id, words]))
  const gone = new Set(edits.remove)
  const steps: Step[] = [
    ...(edits.look && !edits.arrangement ? [wearing(there, edits.look, language)] : []),
    ...read.texts.filter(({ id }) => !gone.has(id) && (changed.has(id) || edits.sizes.some((one) => one.id === id))).map(({ id, ranges, drawn }) => {
      const by = edits.sizes.find((one) => one.id === id)?.by
      return { command: 'text.set', params: { id, fit: true, ...(changed.has(id) ? { text: changed.get(id), ...(ranges?.length ? { ranges: null } : {}) } : {}), ...(by && drawn.fontSize ? { fontSize: Math.max(8, Math.round(drawn.fontSize * by)) } : {}) } }
    }),
    ...(gone.size ? [{ command: 'edit.delete', params: { ids: [...gone] } }] : []),
  ]
  let placed: Placed | null
  if (!edits.arrangement) placed = steps.length > 0 && (await now.steps(steps)) !== null ? { page: page.id, isNew: false, leftOut: [], apart: false } : null
  else {
    const base = { kind: read.kind, arrangement: edits.arrangement, size: there.size, words: read.words, ...(read.picture ? { picture: read.picture } : {}) }
    const plan = edits.look ? { ...base, look: edits.look } : keeping({ ...base, look }, brandOf(now.design))
    if (read.made.composed) placed = await arrange(now, plan, there, language, steps)
    else {
      // The page was not made here and stays as it is: its words go on a new one, as they are wanted.
      const words = editedWords(read.words, told.map((one) => ({ text: one.text, wanted: gone.has(one.id) ? null : (changed.get(one.id) ?? one.text) })))
      if (!words) return done(nothing)
      const instead = !now.morePages
      if (instead && !(await giveUp())) return done()
      placed = await putPlan(latest(), { ...plan, words }, instead ? there : null, language, there.name, { recolors: edits.look !== null, instead })
    }
  }
  done()
  // What was written in the box meanwhile is the next wish.
  if (placed && making.get().text === text) making.set({ text: '' })
  return placed
}
