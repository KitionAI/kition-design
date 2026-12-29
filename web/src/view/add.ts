/** New layers: a text, a shape, a frame, a QR code, a picture or a drawing, put on the page that is worked on; and pages of other files. */
import { base64, toast } from '@kition/base/editor'
import { boxIn, tidy, type Edges, type Point } from '../canvas/geometry'
import { pageOf, type Box, type Page } from '../design/model'
import { typeOf } from '../pictures/pictures'
import type { PictureAssets } from '../pictures/assets'
import type { Step, OpenDesign } from '../openDesign'
import type { Answer } from './live'
import { choose, type Tool } from './view'

/** The color of a new shape in a design without brand colors, and that of a new line. */
const [SHAPE, LINE] = ['#2563EB', '#111827']

export const activePage = ({ design, view }: OpenDesign): Page | undefined => pageOf(design, view.get().page) ?? design.pages[0]
const boxOf = ([left, top, right, bottom]: Edges): Box => ({ x: tidy(left), y: tidy(top), width: tidy(right - left), height: tidy(bottom - top) })
const middle = ({ size }: Page): Point => ({ x: size.width / 2, y: size.height / 2 })
const shortSide = ({ size }: Page): number => Math.min(size.width, size.height)

async function put(openDesign: OpenDesign, command: string, params: Record<string, unknown>): Promise<string | null> {
  const answer = await openDesign.run(command, params)
  const id = typeof answer?.id === 'string' ? answer.id : null
  if (id) choose(openDesign.view, openDesign.design, [id])
  return id
}

const brandFill = ({ design }: OpenDesign) => (design.swatches[0] ? { fillSwatch: design.swatches[0].id } : { fill: { color: { rgb: SHAPE } } })

/** Adds what `tool` makes from one point of the page to another; at its usual size when the hand did not move. */
export async function drawNew(openDesign: OpenDesign, tool: Tool, page: Page, from: Point, box: Edges | null, to: Point): Promise<void> {
  const { view } = openDesign
  view.set({ tool: 'select' })
  const side = Math.round(shortSide(page) / 4)
  const usual: Edges = box ?? [from.x - side / 2, from.y - side / 2, from.x + side / 2, from.y + side / 2]
  const parent = page.id
  if (tool === 'text') return newText(openDesign, page, { x: box ? box[0] : from.x, y: box ? box[1] : from.y, ...(box ? { width: box[2] - box[0] } : {}) })
  if (tool === 'frame') {
    await put(openDesign, 'frame.add', { parent, frame: boxOf(usual), fill: { color: { rgb: '#FFFFFF' } }, clip: true })
  } else if (tool === 'code') {
    const { x, y, width, height } = boxOf(usual)
    await put(openDesign, 'code.add', { parent, text: 'https://', frame: { x, y, width: Math.max(1, Math.min(width, height)) } })
  } else if (tool === 'shape.line') {
    const [start, end] = box ? [from, to] : [{ x: from.x - side, y: from.y }, { x: from.x + side, y: from.y }]
    const [dx, dy] = [end.x - start.x, end.y - start.y]
    const placed = boxIn(null, { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 }, { width: Math.max(1, Math.hypot(dx, dy)), height: 0 }, (Math.atan2(dy, dx) * 180) / Math.PI)
    await put(openDesign, 'shape.add', { parent, ...placed, geometry: { preset: 'line' }, stroke: { color: { rgb: LINE }, width: Math.max(1, Math.round(shortSide(page) / 270)) } })
  } else if (tool.startsWith('shape.')) {
    await put(openDesign, 'shape.add', { parent, frame: boxOf(usual), geometry: { preset: tool.slice('shape.'.length) }, ...brandFill(openDesign) })
  }
}

/** Adds an empty text and lets it be written in. */
async function newText(openDesign: OpenDesign, page: Page, frame: Partial<Box>): Promise<void> {
  const fontSize = Math.max(8, Math.round(shortSide(page) / 20))
  // The words begin where the press was, not under it.
  const y = tidy((frame.y ?? 0) - (frame.width === undefined ? fontSize * 0.65 : 0))
  const id = await put(openDesign, 'text.add', { parent: page.id, text: '', fontSize, frame: { ...frame, x: tidy(frame.x ?? 0), y, ...(frame.width === undefined ? {} : { width: tidy(Math.max(fontSize, frame.width)) }) } })
  if (id) openDesign.view.set({ editing: id, range: [0, 0] })
}

/** Adds words that were pasted. */
export async function addWords(openDesign: OpenDesign, text: string): Promise<void> {
  const page = activePage(openDesign)
  if (!page) return
  const width = tidy(page.size.width * 0.8)
  const fontSize = Math.max(8, Math.round(shortSide(page) / 25))
  await put(openDesign, 'text.add', { parent: page.id, text: text.replace(/\r\n?/g, '\n').slice(0, 20_000), fontSize, frame: { x: tidy((page.size.width - width) / 2), y: tidy(page.size.height / 3), width } })
}

export type PictureFile = { name: string; bytes: Uint8Array }

export const readFiles = (files: readonly File[]): Promise<PictureFile[]> => Promise.all(files.map(async (file) => ({ name: file.name, bytes: new Uint8Array(await file.arrayBuffer()) })))

/** What an image command is given for a file: the host's reference, or its bytes. `null`: it is no picture the kit reads. */
async function pictureParams(assets: PictureAssets | null, { name, bytes }: PictureFile): Promise<Record<string, unknown> | null> {
  const mimeType = typeOf(bytes)
  if (!mimeType) return null
  const asset = await assets?.take(name, mimeType, bytes).catch(() => null)
  return asset ? { asset } : { data: base64(bytes), mimeType }
}

const nameOf = (file: string): string => file.replace(/\.[^.]+$/, '').slice(0, 200)

/** Tells the person what of a file did not come as it was. */
function tellMissing({ t }: OpenDesign, { missingFonts, missingImages }: Answer): void {
  if (Array.isArray(missingFonts) && missingFonts.length) toast.info(t('import.fonts', { fonts: missingFonts.slice(0, 5).join(', ') }))
  if (typeof missingImages === 'number' && missingImages > 0) toast.info(t('import.images', { count: missingImages }))
}

/** Brings in a file as pages of its own, after the page that is worked on, and goes to the first. */
export async function importPages(openDesign: OpenDesign, { name, bytes }: PictureFile): Promise<void> {
  const at = openDesign.design.pages.findIndex(({ id }) => id === activePage(openDesign)?.id)
  const named = nameOf(name)
  const answer = await openDesign.run('file.import', { base64: base64(bytes), index: at + 1, ...(named ? { name: named } : {}) })
  const [first] = Array.isArray(answer?.pages) ? (answer.pages as unknown[]) : []
  if (!answer || typeof first !== 'string') return
  openDesign.view.set({ page: first, selected: [], editing: null })
  tellMissing(openDesign, answer)
}

/** Files that programs draw in, by their names: `file.import` reads them. */
const [DRAWING, DOCUMENT] = [/\.svg$/i, /\.(pdf|ai)$/i]

/** How large a drawing says it is. */
async function sizeOfDrawing(bytes: Uint8Array): Promise<{ width: number; height: number } | null> {
  const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/svg+xml' }))
  const image = new Image()
  image.src = url
  const read = await image.decode().then(() => true, () => false)
  URL.revokeObjectURL(url)
  return read && image.naturalWidth && image.naturalHeight ? { width: image.naturalWidth, height: image.naturalHeight } : null
}

/** Adds a drawing to the page as layers that can be changed, with its middle at `at`. */
async function addDrawing(openDesign: OpenDesign, { name, bytes }: PictureFile, at?: Point): Promise<void> {
  const page = activePage(openDesign)
  if (!page) return
  const [size, { x, y }, named] = [await sizeOfDrawing(bytes), at ?? middle(page), nameOf(name)]
  const box = size && placed(page, size, { x, y })
  const answer = await openDesign.run('file.import', { base64: base64(bytes), parent: page.id, ...(named ? { name: named } : {}), ...(box ? { frame: box } : {}) })
  const ids = Array.isArray(answer?.ids) ? (answer.ids as unknown[]).filter((id): id is string => typeof id === 'string') : []
  if (!answer || !ids.length) return
  choose(openDesign.view, openDesign.design, ids)
  tellMissing(openDesign, answer)
}

/** Adds files that were let go of or pasted: pictures and drawings on the page, a document as pages of its own. */
export async function addFiles(openDesign: OpenDesign, assets: PictureAssets | null, files: readonly PictureFile[], at?: Point): Promise<void> {
  const [drawings, documents] = [DRAWING, DOCUMENT].map((kind) => files.filter(({ name }) => kind.test(name)))
  await addPictures(openDesign, assets, files.filter(({ name }) => !DRAWING.test(name) && !DOCUMENT.test(name)), at, 'file.unread')
  for (const file of drawings ?? []) await addDrawing(openDesign, file, at)
  for (const file of documents ?? []) await importPages(openDesign, file)
}

/** The box of something new with its middle at a point: at its own size, but no larger than most of the page. */
function placed(page: Page, size: { width: number; height: number }, { x, y }: Point): Box {
  const scale = Math.min(1, (page.size.width * 0.6) / size.width, (page.size.height * 0.6) / size.height)
  const [width, height] = [tidy(size.width * scale), tidy(size.height * scale)]
  return { x: tidy(x - width / 2), y: tidy(y - height / 2), width, height }
}

/** The size of a picture in pixels, turned as a camera says. */
async function sizeOf(bytes: Uint8Array): Promise<{ width: number; height: number } | null> {
  const bitmap = await createImageBitmap(new Blob([new Uint8Array(bytes)])).catch(() => null)
  if (!bitmap) return null
  const { width, height } = bitmap
  bitmap.close()
  return { width, height }
}

/** Adds pictures as one step, the first with its middle at `at`, the others a little further each. */
export async function addPictures(openDesign: OpenDesign, assets: PictureAssets | null, files: readonly PictureFile[], at?: Point, unread = 'picture.unread'): Promise<void> {
  const page = activePage(openDesign)
  if (!page || !files.length) return
  const steps: Step[] = []
  for (const file of files) {
    const [params, size] = await Promise.all([pictureParams(assets, file), sizeOf(file.bytes)])
    if (!params) continue
    const { x, y } = at ?? middle(page)
    const by = steps.length * Math.round(shortSide(page) / 40)
    const frame = size ? placed(page, size, { x: x + by, y: y + by }) : undefined
    const name = nameOf(file.name)
    steps.push({ command: 'image.add', params: { parent: page.id, ...params, ...(name ? { name } : {}), ...(frame ? { frame } : {}) } })
  }
  if (steps.length < files.length) toast.error(openDesign.t(unread))
  if (!steps.length) return
  const answers = await openDesign.steps(steps)
  const ids = (answers ?? []).flatMap(({ id }) => (typeof id === 'string' ? [id] : []))
  if (ids.length) choose(openDesign.view, openDesign.design, ids)
}

/** Puts another file in the place of a picture; the part that was cut out of the old one is not that of the new. */
export async function replacePicture(openDesign: OpenDesign, assets: PictureAssets | null, id: string, file: PictureFile): Promise<void> {
  const params = await pictureParams(assets, file)
  if (params) await openDesign.run('image.set', { id, ...params, crop: null, focus: null })
  else toast.error(openDesign.t('picture.unread'))
}
