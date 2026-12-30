/** New layers: a text, a shape, a frame, a QR code, a picture or a drawing, put on the page that is worked on; and pages of other files. */
import { base64, toast } from '@kition/base/editor'
import { boxIn, edgesOf, tidy, type Edges, type Point } from '../canvas/geometry'
import { pageOf, type Box, type Page } from '../design/model'
import { typeOf } from '../pictures/pictures'
import type { PictureAssets } from '../pictures/assets'
import type { Step, OpenDesign } from '../openDesign'
import type { Mark } from '../make/marks'
import { displayFor, LOOKS, paintsOf, textFor, type Look, type Paint } from '../make/looks'
import { ROLE_NAMES } from '../make/words'
import type { Answer } from './live'
import { choose, type Tool } from './view'

/** The color of a new shape in a design without brand colors, and that of a new line. */
const [SHAPE, LINE] = ['#2563EB', '#111827']

export const activePage = ({ design, view }: OpenDesign): Page | undefined => pageOf(design, view.get().page) ?? design.pages[0]
const boxOf = ([left, top, right, bottom]: Edges): Box => ({ x: tidy(left), y: tidy(top), width: tidy(right - left), height: tidy(bottom - top) })
const middle = ({ size }: Page): Point => ({ x: size.width / 2, y: size.height / 2 })
const shortSide = ({ size }: Page): number => Math.min(size.width, size.height)

/**
 * Where something new of this size lies on the least of what is there, words before all else, and nearest to the
 * middle of the page: what is added is seen, and covers nothing.
 */
function roomFor({ design, views }: OpenDesign, page: Page, width: number, height: number): Point {
  const { size } = page
  const drawn = views.get(page.id)
  const there = [...design.layers.values()].flatMap(({ id, kind, page: of, hidden }) => {
    const place = drawn?.frames[id]
    if (of !== page.id || hidden || !place || kind === 'group' || (kind === 'frame' && drawn.plain.has(id))) return []
    const [left, top, right, bottom] = edgesOf(place)
    // What fills most of the page is its background.
    return (right - left) * (bottom - top) > size.width * size.height * 0.6 ? [] : [{ left, top, right, bottom, weight: kind === 'text' ? 8 : 1 }]
  })
  const [margin, center] = [Math.min(size.width, size.height) * 0.06, middle(page)]
  const steps = (long: number, side: number) => {
    const free = Math.max(0, long - side - 2 * margin)
    return Array.from({ length: 13 }, (_, at) => (free ? margin + (free * at) / 12 : (long - side) / 2) + side / 2)
  }
  let best = { cost: Infinity, at: center }
  for (const x of steps(size.width, width)) {
    for (const y of steps(size.height, height)) {
      const covered = there.reduce((sum, { left, top, right, bottom, weight }) => sum + weight * Math.max(0, Math.min(right, x + width / 2) - Math.max(left, x - width / 2)) * Math.max(0, Math.min(bottom, y + height / 2) - Math.max(top, y - height / 2)), 0)
      const cost = covered / (width * height) + Math.hypot(x - center.x, y - center.y) / Math.hypot(size.width, size.height) / 4
      if (cost < best.cost - 1e-6) best = { cost, at: { x, y } }
    }
  }
  return best.at
}

async function put(openDesign: OpenDesign, command: string, params: Record<string, unknown>): Promise<string | null> {
  const answer = await openDesign.run(command, params)
  const id = typeof answer?.id === 'string' ? answer.id : null
  if (id) choose(openDesign.view, openDesign.design, [id])
  return id
}

const brandFill = ({ design }: OpenDesign) => (design.swatches[0] ? { fillSwatch: design.swatches[0].id } : { fill: { color: { rgb: SHAPE } } })

/** Adds what `tool` makes from one point of the page to another; at its usual size when the hand did not move. */
export async function drawNew(openDesign: OpenDesign, tool: Tool, page: Page, from: Point, box: Edges | null, to: Point, name?: string): Promise<void> {
  const { view } = openDesign
  view.set({ tool: 'select' })
  const side = Math.round(shortSide(page) / 4)
  const usual: Edges = box ?? [from.x - side / 2, from.y - side / 2, from.x + side / 2, from.y + side / 2]
  const parent = page.id
  const called = name ? { name } : {}
  if (tool === 'text') return newText(openDesign, page, { x: box ? box[0] : from.x, y: box ? box[1] : from.y, ...(box ? { width: box[2] - box[0] } : {}) })
  if (tool === 'frame') {
    await put(openDesign, 'frame.add', { parent, ...called, frame: boxOf(usual), fill: { color: { rgb: '#FFFFFF' } }, clip: true })
  } else if (tool === 'code') {
    const { x, y, width, height } = boxOf(usual)
    await put(openDesign, 'code.add', { parent, ...called, text: 'https://', frame: { x, y, width: Math.max(1, Math.min(width, height)) } })
  } else if (tool === 'shape.line') {
    const [start, end] = box ? [from, to] : [{ x: from.x - side, y: from.y }, { x: from.x + side, y: from.y }]
    const [dx, dy] = [end.x - start.x, end.y - start.y]
    const placed = boxIn(null, { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 }, { width: Math.max(1, Math.hypot(dx, dy)), height: 0 }, (Math.atan2(dy, dx) * 180) / Math.PI)
    await put(openDesign, 'shape.add', { parent, ...called, ...placed, geometry: { preset: 'line' }, stroke: { color: { rgb: LINE }, width: Math.max(1, Math.round(shortSide(page) / 270)) } })
  } else if (tool.startsWith('shape.')) {
    await put(openDesign, 'shape.add', { parent, ...called, frame: boxOf(usual), geometry: { preset: tool.slice('shape.'.length) }, ...brandFill(openDesign) })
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

export type Sample = 'title' | 'subtitle' | 'body'
/** How many times the letters of each go in the shorter side of a page. */
const SAMPLE_SHARE: Readonly<Record<Sample, number>> = { title: 9, subtitle: 20, body: 30 }

/** The look whose colors the design has, for the letters that go with them. */
const lookOfDesign = ({ design }: OpenDesign): Look => LOOKS.find(({ colors }) => design.swatches.some(({ id, color }) => id === paintsOf(design)?.main && color.rgb.toUpperCase() === colors.main)) ?? LOOKS[0]!

/** Adds words in the middle of the page in the letters of its look, all of them chosen, to be written over. */
export async function addSample(openDesign: OpenDesign, sample: Sample, text: string): Promise<void> {
  const page = activePage(openDesign)
  if (!page) return
  const { design, language, view } = openDesign
  const [paints, look] = [paintsOf(design), lookOfDesign(openDesign)]
  const width = tidy(page.size.width * 0.8)
  const fontSize = Math.max(8, Math.round(shortSide(page) / SAMPLE_SHARE[sample]))
  // Below what is there already of its kind, rather than on it.
  const beside = page.layers.filter(({ kind, frame }) => kind === 'text' && Math.abs(frame.x + frame.width / 2 - page.size.width / 2) < 2).map(({ frame }) => frame.y + frame.height)
  const top = Math.min(page.size.height - fontSize * 2, Math.max(page.size.height * (sample === 'title' ? 0.3 : 0.45), ...beside.map((low) => low + fontSize * 0.4)))
  const id = await put(openDesign, 'text.add', {
    parent: page.id,
    name: ROLE_NAMES[language][sample === 'body' ? 'detail' : sample],
    text,
    ...(sample === 'title' ? displayFor(look, text) : textFor(look, text)),
    fontSize,
    align: 'center',
    frame: { x: tidy((page.size.width - width) / 2), y: tidy(top), width },
    ...(paints ? { colorSwatch: paints[sample === 'title' ? 'main' : 'ink'] } : {}),
  })
  if (id) view.set({ editing: id, range: [0, [...text].length] })
}

/** Puts what a tool draws where the page has room, at its usual size and under this name. */
export async function drawThere(openDesign: OpenDesign, tool: Tool, name: string): Promise<void> {
  const page = activePage(openDesign)
  if (!page) return
  const side = Math.round(shortSide(page) / 4)
  const at = tool === 'shape.line' ? roomFor(openDesign, page, 2 * side, 8) : roomFor(openDesign, page, side, side)
  await drawNew(openDesign, tool, page, at, null, at, name)
}

/** Adds a mark as one group of shapes, in the colors of the brand where there are any. */
export async function addMark(openDesign: OpenDesign, { parts }: Mark, name: string): Promise<void> {
  const page = activePage(openDesign)
  if (!page) return
  const paints = paintsOf(openDesign.design)
  const size = Math.round(shortSide(page) / 4)
  const { x, y } = roomFor(openDesign, page, size, size)
  const frame = { x: tidy(x - size / 2), y: tidy(y - size / 2), width: size, height: size }
  const color: Readonly<Record<'main' | 'accent' | 'hole', [Paint, string]>> = { main: ['main', '#1F2937'], accent: ['accent', '#F59E0B'], hole: ['paper', '#FFFFFF'] }
  const steps: Step[] = parts.map(({ d, paint, turn }) => {
    const [brand, plain] = color[paint]
    return { command: 'shape.add', params: { parent: page.id, name, frame, geometry: { paths: [{ width: 100, height: 100, d, filled: true }] }, ...(paints ? { fillSwatch: paints[brand] } : { fill: { color: { rgb: plain } } }), ...(turn ? { rotation: turn } : {}) } }
  })
  if (steps.length > 1) steps.push({ command: 'arrange.group', params: { ids: parts.map((_, at) => `$${at}`), name } })
  const id = (await openDesign.steps(steps))?.at(-1)?.id
  if (typeof id === 'string') choose(openDesign.view, openDesign.design, [id])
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

/** The message that says why a picture was not added. */
export type NoPicture = 'picture.unread' | 'picture.unkept'

/**
 * What an image command is given for a file: the reference the host keeps it under. It is refused when it is no
 * picture the kit reads, and where the host keeps none: the bytes are never written into the design instead.
 */
async function pictureParams(assets: PictureAssets | null, { name, bytes }: PictureFile): Promise<{ asset: object } | NoPicture> {
  const mimeType = typeOf(bytes)
  if (!mimeType) return 'picture.unread'
  const asset = await assets?.take(name, mimeType, bytes).catch(() => null)
  return asset ? { asset } : 'picture.unkept'
}

const nameOf = (file: string): string => file.replace(/\.[^.]+$/, '').slice(0, 200)

/** Tells the person what of a file did not come as it was. */
function tellMissing({ t }: OpenDesign, { missingFonts, missingImages }: Answer): void {
  if (Array.isArray(missingFonts) && missingFonts.length) toast.info(t('import.fonts', { fonts: missingFonts.slice(0, 5).join(', ') }))
  if (typeof missingImages === 'number' && missingImages > 0) toast.info(t('import.images', { count: missingImages }))
}

/**
 * Brings in a file as pages of its own, after the page that is worked on, and goes to the first. A picture is added to
 * the page, as when it is let go of there: the host keeps it, or it is refused.
 */
export async function importPages(openDesign: OpenDesign, file: PictureFile): Promise<void> {
  const { name, bytes } = file
  if (typeOf(bytes)) return addPictures(openDesign, openDesign.assets, [file])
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
  const [size, named] = [await sizeOfDrawing(bytes), nameOf(name)]
  const box = size && boxFor(openDesign, page, size, at)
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

/** The box of something new of this size: about `at`, or where the page has room, so that it does not lie on the words. */
function boxFor(openDesign: OpenDesign, page: Page, size: { width: number; height: number }, at?: Point): Box {
  const { width, height } = placed(page, size, middle(page))
  return placed(page, size, at ?? roomFor(openDesign, page, width, height))
}

/** The size of a picture in pixels, turned as a camera says. */
async function sizeOf(bytes: Uint8Array): Promise<{ width: number; height: number } | null> {
  const bitmap = await createImageBitmap(new Blob([new Uint8Array(bytes)])).catch(() => null)
  if (!bitmap) return null
  const { width, height } = bitmap
  bitmap.close()
  return { width, height }
}

/** Adds pictures as one step, the first with its middle at `at` or where there is room, the others a little further each. */
export async function addPictures(openDesign: OpenDesign, assets: PictureAssets | null, files: readonly PictureFile[], at?: Point, unread = 'picture.unread'): Promise<void> {
  const page = activePage(openDesign)
  if (!page || !files.length) return
  const [steps, refused] = [[] as Step[], new Set<NoPicture>()]
  let first: Point | undefined = at
  for (const file of files) {
    const [params, size] = await Promise.all([pictureParams(assets, file), sizeOf(file.bytes)])
    if (typeof params === 'string') {
      refused.add(params)
      continue
    }
    if (size && !first) {
      const { x, y, width, height } = boxFor(openDesign, page, size)
      first = { x: x + width / 2, y: y + height / 2 }
    }
    const { x, y } = first ?? middle(page)
    const by = steps.length * Math.round(shortSide(page) / 40)
    const frame = size ? placed(page, size, { x: x + by, y: y + by }) : undefined
    const name = nameOf(file.name)
    steps.push({ command: 'image.add', params: { parent: page.id, ...params, ...(name ? { name } : {}), ...(frame ? { frame } : {}) } })
  }
  if (refused.has('picture.unread')) toast.error(openDesign.t(unread))
  if (refused.has('picture.unkept')) toast.error(openDesign.t('picture.unkept'))
  if (!steps.length) return
  const answers = await openDesign.steps(steps)
  const ids = (answers ?? []).flatMap(({ id }) => (typeof id === 'string' ? [id] : []))
  if (ids.length) choose(openDesign.view, openDesign.design, ids)
}

/** Puts another file in the place of a picture; the part that was cut out of the old one is not that of the new. */
export async function replacePicture(openDesign: OpenDesign, assets: PictureAssets | null, id: string, file: PictureFile): Promise<void> {
  const params = await pictureParams(assets, file)
  if (typeof params === 'string') toast.error(openDesign.t(params))
  else await openDesign.run('image.set', { id, ...params, crop: null, focus: null })
}
