/** New layers: a text, a shape, a frame, a QR code or a picture, put on the page that is worked on. */
import { base64, toast } from '@kition/sdk/editor'
import { boxIn, tidy, type Edges, type Point } from '../canvas/geometry'
import { pageOf, type Box, type Page } from '../design/model'
import { typeOf } from '../pictures/pictures'
import type { PictureAssets } from '../pictures/assets'
import type { Step, Visual } from '../visual'
import { choose, type Tool } from './view'

/** The color of a new shape in a design without brand colors, and that of a new line. */
const [SHAPE, LINE] = ['#2563EB', '#111827']

export const activePage = ({ design, view }: Visual): Page | undefined => pageOf(design, view.get().page) ?? design.pages[0]
const boxOf = ([left, top, right, bottom]: Edges): Box => ({ x: tidy(left), y: tidy(top), width: tidy(right - left), height: tidy(bottom - top) })
const middle = ({ size }: Page): Point => ({ x: size.width / 2, y: size.height / 2 })
const shortSide = ({ size }: Page): number => Math.min(size.width, size.height)

async function put(visual: Visual, command: string, params: Record<string, unknown>): Promise<string | null> {
  const answer = await visual.run(command, params)
  const id = typeof answer?.id === 'string' ? answer.id : null
  if (id) choose(visual.view, visual.design, [id])
  return id
}

const brandFill = ({ design }: Visual) => (design.swatches[0] ? { fillSwatch: design.swatches[0].id } : { fill: { color: { rgb: SHAPE } } })

/** Adds what `tool` makes from one point of the page to another; at its usual size when the hand did not move. */
export async function drawNew(visual: Visual, tool: Tool, page: Page, from: Point, box: Edges | null, to: Point): Promise<void> {
  const { view } = visual
  view.set({ tool: 'select' })
  const side = Math.round(shortSide(page) / 4)
  const usual: Edges = box ?? [from.x - side / 2, from.y - side / 2, from.x + side / 2, from.y + side / 2]
  const parent = page.id
  if (tool === 'text') return newText(visual, page, { x: box ? box[0] : from.x, y: box ? box[1] : from.y, ...(box ? { width: box[2] - box[0] } : {}) })
  if (tool === 'frame') {
    await put(visual, 'frame.add', { parent, frame: boxOf(usual), fill: { color: { rgb: '#FFFFFF' } }, clip: true })
  } else if (tool === 'code') {
    const { x, y, width, height } = boxOf(usual)
    await put(visual, 'code.add', { parent, text: 'https://', frame: { x, y, width: Math.max(1, Math.min(width, height)) } })
  } else if (tool === 'shape.line') {
    const [start, end] = box ? [from, to] : [{ x: from.x - side, y: from.y }, { x: from.x + side, y: from.y }]
    const [dx, dy] = [end.x - start.x, end.y - start.y]
    const placed = boxIn(null, { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 }, { width: Math.max(1, Math.hypot(dx, dy)), height: 0 }, (Math.atan2(dy, dx) * 180) / Math.PI)
    await put(visual, 'shape.add', { parent, ...placed, geometry: { preset: 'line' }, stroke: { color: { rgb: LINE }, width: Math.max(1, Math.round(shortSide(page) / 270)) } })
  } else if (tool.startsWith('shape.')) {
    await put(visual, 'shape.add', { parent, frame: boxOf(usual), geometry: { preset: tool.slice('shape.'.length) }, ...brandFill(visual) })
  }
}

/** Adds an empty text and lets it be written in. */
async function newText(visual: Visual, page: Page, frame: Partial<Box>): Promise<void> {
  const fontSize = Math.max(8, Math.round(shortSide(page) / 20))
  // The words begin where the press was, not under it.
  const y = tidy((frame.y ?? 0) - (frame.width === undefined ? fontSize * 0.65 : 0))
  const id = await put(visual, 'text.add', { parent: page.id, text: '', fontSize, frame: { ...frame, x: tidy(frame.x ?? 0), y, ...(frame.width === undefined ? {} : { width: tidy(Math.max(fontSize, frame.width)) }) } })
  if (id) visual.view.set({ editing: id, range: [0, 0] })
}

/** Adds words that were pasted. */
export async function addWords(visual: Visual, text: string): Promise<void> {
  const page = activePage(visual)
  if (!page) return
  const width = tidy(page.size.width * 0.8)
  const fontSize = Math.max(8, Math.round(shortSide(page) / 25))
  await put(visual, 'text.add', { parent: page.id, text: text.replace(/\r\n?/g, '\n').slice(0, 20_000), fontSize, frame: { x: tidy((page.size.width - width) / 2), y: tidy(page.size.height / 3), width } })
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

/** The size of a picture in pixels, turned as a camera says. */
async function sizeOf(bytes: Uint8Array): Promise<{ width: number; height: number } | null> {
  const bitmap = await createImageBitmap(new Blob([new Uint8Array(bytes)])).catch(() => null)
  if (!bitmap) return null
  const { width, height } = bitmap
  bitmap.close()
  return { width, height }
}

/** Adds pictures as one step, the first with its middle at `at`, the others a little further each. */
export async function addPictures(visual: Visual, assets: PictureAssets | null, files: readonly PictureFile[], at?: Point): Promise<void> {
  const page = activePage(visual)
  if (!page || !files.length) return
  const steps: Step[] = []
  for (const file of files) {
    const [params, size] = await Promise.all([pictureParams(assets, file), sizeOf(file.bytes)])
    if (!params) continue
    const { x, y } = at ?? middle(page)
    const by = steps.length * Math.round(shortSide(page) / 40)
    const scale = size ? Math.min(1, (page.size.width * 0.6) / size.width, (page.size.height * 0.6) / size.height) : 0
    const box = size ? { width: tidy(size.width * scale), height: tidy(size.height * scale) } : null
    const frame = box ? { x: tidy(x + by - box.width / 2), y: tidy(y + by - box.height / 2), ...box } : undefined
    const name = file.name.replace(/\.[^.]+$/, '').slice(0, 200)
    steps.push({ command: 'image.add', params: { parent: page.id, ...params, ...(name ? { name } : {}), ...(frame ? { frame } : {}) } })
  }
  if (steps.length < files.length) toast.error(visual.t('picture.unread'))
  if (!steps.length) return
  const answers = await visual.steps(steps)
  const ids = (answers ?? []).flatMap(({ id }) => (typeof id === 'string' ? [id] : []))
  if (ids.length) choose(visual.view, visual.design, ids)
}

/** Puts another file in the place of a picture; the part that was cut out of the old one is not that of the new. */
export async function replacePicture(visual: Visual, assets: PictureAssets | null, id: string, file: PictureFile): Promise<void> {
  const params = await pictureParams(assets, file)
  if (params) await visual.run('image.set', { id, ...params, crop: null, focus: null })
  else toast.error(visual.t('picture.unread'))
}
