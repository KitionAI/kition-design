/** What several arrangements are made of. */
import type { Board, Rect } from '../board'
import { linesAt } from '../letters'
import type { Paint } from '../looks'

type Head = { ground: Paint; width: number; height: number; lines?: number; most?: number; align?: 'left' | 'center'; title?: Paint; kicker?: Paint; quiet?: Paint; subtitle?: boolean }

/** The small heading, the title as large as there is room, and the subtitle, below each other. */
export function head(board: Board, parent: string, { ground, width, height, lines = 3, most, align = 'left', title, kicker, quiet, subtitle: says = true }: Head): void {
  const { words, body } = board
  const [paint, centered] = [board.on(ground), align === 'center' ? { align: 'center' } : {}]
  const subtitle = says ? words.subtitle : undefined
  const small = subtitle ? board.fits(subtitle, body * 1.22, width, 2) : 0
  const gap = body * 0.62
  const above = words.kicker ? body * 1.3 + gap : 0
  const below = subtitle ? linesAt(subtitle, small, width, board.plain(subtitle).fontFamily) * small * 1.45 + gap : 0
  const set = board.title({ width, height: Math.max(body * 2, height - above - below), lines, ...(most ? { most } : {}) })
  const holder = board.column({ width }, { gap, align: align === 'center' ? 'center' : 'start' }, { in: parent })
  if (words.kicker) board.write('kicker', words.kicker, board.plain(words.kicker, 700), body, kicker ?? board.first(ground, 'accent', 'main'), { in: holder, letterSpacing: 0.04 })
  board.write('title', set.text, set.face, set.size, title ?? paint, { in: holder, lineSpacing: set.spacing, ...centered })
  if (subtitle) board.write('subtitle', subtitle, board.plain(subtitle), small, quiet ?? paint, { in: holder, fill: true, lineSpacing: 1.45, ...centered })
}

/** The facts below each other; the first is the most important, a date or a place. */
export function facts(board: Board, parent: string, paint: Paint, width: number, { size = board.body, align = 'left', most = 4 }: { size?: number; align?: 'left' | 'center'; most?: number } = {}): void {
  const { details = [], brand } = board.words
  const said = details.slice(0, most)
  if (!said.length && !brand) return
  const holder = board.column({ width }, { gap: size * 0.28, align: align === 'center' ? 'center' : 'start' }, { in: parent })
  const centered = align === 'center' ? { align: 'center' } : {}
  for (const [at, one] of said.entries()) board.write('detail', one, board.plain(one, at === 0 ? 700 : 400), board.fits(one, size, width, 2), paint, { in: holder, fill: true, lineSpacing: 1.4, ...centered })
  if (brand && !said.length) board.write('brand', brand, board.plain(brand, 700), size, paint, { in: holder, ...centered })
}

/** How high `facts` comes out. */
export const factsHeight = (board: Board, width: number, size = board.body, most = 4): number =>
  (board.words.details ?? []).slice(0, most).reduce((sum, one) => sum + linesAt(one, size, width) * size * 1.4 + size * 0.28, 0) || (board.words.brand ? size * 1.4 : 0)

/** What to do, as a button that is only seen. */
export function pill(board: Board, parent: string, ground: Paint, size = board.body): void {
  const { action } = board.words
  if (!action) return
  const holder = board.row({}, { pad: { left: size * 0.95, right: size * 0.95, top: size * 0.42, bottom: size * 0.42 }, align: 'center' }, { in: parent, paint: ground, radius: size * 1.2, name: action })
  board.write('action', action, board.plain(action, 700), size, board.on(ground), { in: holder })
}

/** Outlines of one tile, in 100 × 100. */
const TILES: readonly string[] = [
  'M0 0H100A100 100 0 0 1 0 100Z',
  'M100 0V100A100 100 0 0 1 0 0Z',
  'M100 100H0A100 100 0 0 1 100 0Z',
  'M0 100V0A100 100 0 0 1 100 100Z',
  'M0 50A50 50 0 0 1 100 50V100H0Z',
  'M50 0A50 50 0 0 1 50 100A50 50 0 0 1 50 0Z',
  'M0 0H50A50 50 0 0 1 100 50V100H50A50 50 0 0 1 0 50Z',
  'M100 0H50A50 50 0 0 0 0 50V100H50A50 50 0 0 0 100 50Z',
]

/** A field of plain figures. The same `seed` gives the same one. */
export function tiles(board: Board, place: Rect, ground: Paint, paints: readonly Paint[], across: number, seed = 1): void {
  // Whole points: figures that share an edge between two pixels would show a seam.
  const cell = Math.ceil(place.width / across)
  const rect = { x: Math.round(place.x), y: Math.round(place.y), width: Math.round(place.width), height: Math.round(place.height) }
  const down = Math.ceil(rect.height / cell - 0.02)
  const holder = board.add('frame.add', { parent: board.given.page, frame: rect, fillSwatch: board.swatch(ground), clip: true, name: board.given.language === 'zh' ? '图案' : 'Pattern' })
  let state = seed * 7919 + 13
  const next = (most: number) => {
    state = (state * 48271) % 2147483647
    return state % most
  }
  let before = -1
  const figures: (() => void)[] = []
  for (let at = 0; at < across * down; at += 1) {
    const [x, y] = [(at % across) * cell, Math.floor(at / across) * cell]
    let paint = next(paints.length)
    if (paint === before) paint = (paint + 1) % paints.length
    before = paint
    const [back, front] = [paints[(paint + 1 + next(Math.max(1, paints.length - 1))) % paints.length], paints[paint] ?? 'main']
    if (back && back !== front && next(3) > 0) board.shape({ x, y, width: cell + 1, height: cell + 1 }, back, { in: holder })
    const d = TILES[next(TILES.length)] ?? 'M0 0H100V100H0Z'
    // Each reaches a little over its edge: seen small, no line shows between two of one color.
    figures.push(() => board.shape({ x, y, width: cell + 1, height: cell + 1 }, front, { in: holder, d }))
  }
  for (const draw of figures) draw()
}
