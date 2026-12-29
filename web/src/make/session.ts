/** What the person asked the model for and what came of it, kept while the panels come and go. */
import type { OpenDesign, Step } from '../openDesign'
import { activePage } from '../view/add'
import { createStore, type Store } from '../view/store'
import { askForPicture, askToEdit, askToMake, isEmpty, type Refusal } from './ask'
import { KIND_SIZES, kindOf, type Kind } from './kinds'
import { brandOf, keeping, leading, lookNow, putPlan, readPage, wearing } from './place'
import type { Picture } from './plan'
import type { Wish } from './vary'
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

/** Changes the page as the person said: all of it as one step to undo, or nothing. Whether anything was changed. */
export async function changePage(openDesign: OpenDesign, latest: () => OpenDesign): Promise<boolean> {
  const { host, making, language } = openDesign
  const { text, request: before } = making.get()
  const [said, active] = [text.trim(), activePage(openDesign)]
  if (!said || !active) return false
  const page = leading(openDesign, active)
  const request = before + 1
  making.set({ busy: 'changing', refusal: null, request })
  const done = (refusal: Refusal | null = null) => making.get().request === request && making.set({ busy: null, refusal })
  const read = await readPage(openDesign, page)
  if (!read) {
    done({ reason: 'nothing', message: '' })
    return false
  }
  const look = lookNow(openDesign, read.texts)
  const told = read.texts.map(({ id, name, text: words, drawn }) => ({ id, name, text: words ?? drawn.text ?? '', size: drawn.fontSize ?? 0 }))
  const answer = await askToEdit(host, said, told, read.kind, read.words, read.picture !== undefined, brandOf(openDesign.design) ?? look.colors, look)
  if (making.get().request !== request) return false
  if (!answer.ok) {
    done(answer)
    return false
  }
  const edits = answer.value
  if (isEmpty(edits)) {
    done({ reason: 'nothing', message: '' })
    return false
  }
  // The design as it is now: another person may have worked on it while the model wrote.
  const now = latest()
  const there = now.design.pages.find(({ id }) => id === page.id)
  if (!there) {
    done()
    return false
  }
  const changed = new Map(edits.texts.map(({ id, text: words }) => [id, words]))
  const gone = new Set(edits.remove)
  let made: boolean
  if (edits.arrangement) {
    const words = await readPage(now, there, (texts) => texts.filter(({ id }) => !gone.has(id)).map((one) => (changed.has(one.id) ? { ...one, text: changed.get(one.id) ?? '' } : one)))
    const base = { kind: read.kind, arrangement: edits.arrangement, size: there.size, ...(read.picture ? { picture: read.picture } : {}) }
    made = words !== null && (await putPlan(now, edits.look ? { ...base, look: edits.look, words: words.words } : keeping({ ...base, look, words: words.words }, brandOf(now.design)), there, language, there.name, edits.look !== null)) !== null
  } else {
    const has = (id: string) => now.design.layers.has(id) && !gone.has(id)
    const steps: Step[] = [
      ...(edits.look ? [wearing(there, edits.look, language)] : []),
      ...read.texts.filter(({ id }) => has(id) && (changed.has(id) || edits.sizes.some((one) => one.id === id))).map(({ id, ranges, drawn }) => {
        const by = edits.sizes.find((one) => one.id === id)?.by
        return { command: 'text.set', params: { id, fit: true, ...(changed.has(id) ? { text: changed.get(id), ...(ranges?.length ? { ranges: null } : {}) } : {}), ...(by && drawn.fontSize ? { fontSize: Math.max(8, Math.round(drawn.fontSize * by)) } : {}) } }
      }),
      ...([...gone].some((id) => now.design.layers.has(id)) ? [{ command: 'edit.delete', params: { ids: [...gone].filter((id) => now.design.layers.has(id)) } }] : []),
    ]
    made = steps.length > 0 && (await now.steps(steps)) !== null
  }
  done()
  if (made) making.set({ text: '' })
  return made
}
