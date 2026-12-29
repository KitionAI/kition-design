/** Arrangements for logos: a name, a mark or a first letter, and little else. */
import type { Board } from '../board'
import { isWide, widthOf } from '../letters'
import type { Paint } from '../looks'
import { MARKS, MARKS_ZH, type Mark } from '../marks'

type Grounds = { ground: Paint; main: Paint; accent: Paint; name: Paint }

/** On paper in the main color; `dark` turns that about. */
const grounds = (board: Board, dark: boolean): Grounds => (dark ? { ground: 'main', main: board.on('main'), accent: 'accent', name: board.on('main') } : { ground: 'paper', main: 'main', accent: 'accent', name: board.first('paper', 'main', 'ink') })

function draw(board: Board, mark: Mark, size: number, at: { x: number; y: number } | null, parent: string, colors: Grounds): void {
  const holder = board.add('frame.add', { parent, name: board.given.language === 'zh' ? '图形' : 'Mark', frame: { ...(at ?? {}), width: size, height: size } })
  for (const { d, paint, turn } of mark.parts) {
    board.shape({ x: 0, y: 0, width: size, height: size }, paint === 'hole' ? colors.ground : colors[paint], { in: holder, d, ...(turn ? { rotation: turn } : {}) })
  }
}

/** The name on one line, or two when it is long. */
function name(board: Board, parent: string, paint: Paint, width: number, most: number, lines = 2): void {
  const set = board.title({ width, height: most * 1.12 * lines, lines, most })
  board.write('title', set.text, set.face, set.size, paint, { in: parent, lineSpacing: 1.1, align: 'center', letterSpacing: isWide(set.text) ? 0.06 : -0.01 })
}

function line(board: Board, parent: string, paint: Paint, width: number, size: number): void {
  const { subtitle } = board.words
  if (!subtitle) return
  const spaced = isWide(subtitle) ? 0.24 : 0.16
  const now = Math.min(size, (width * 0.96) / Math.max(1, widthOf(subtitle, '', spaced)))
  board.write('subtitle', subtitle, board.plain(subtitle), now, paint, { in: parent, letterSpacing: spaced })
}

export type LogoForm = (board: Board, mark: Mark) => void

const above = (dark: boolean): LogoForm => (board, mark) => {
  const { side, inside } = board
  const colors = grounds(board, dark)
  board.ground(colors.ground)
  const outer = board.column({ ...inside }, { align: 'center', distribute: 'center', gap: side * 0.055 })
  draw(board, mark, side * 0.42, null, outer, colors)
  const words = board.column({}, { align: 'center', gap: side * 0.018 }, { in: outer })
  name(board, words, colors.name, side * 0.82, side * 0.17)
  line(board, words, colors.name, side * 0.76, side * 0.042)
}

const beside = (dark: boolean): LogoForm => (board, mark) => {
  const { side, inside } = board
  const colors = grounds(board, dark)
  board.ground(colors.ground)
  const face = board.display(board.words.title)
  const set = board.title({ width: side * 0.58, height: side * 0.3, lines: 2, most: side * 0.2 })
  const lines = set.text.split('\n').length
  const size = Math.min(side * 0.3, Math.max(side * 0.19, set.size * (lines > 1 ? 2.1 : 1.35)))
  const outer = board.row({ ...inside }, { align: 'center', distribute: 'center', gap: size * 0.24 })
  draw(board, mark, size, null, outer, colors)
  const words = board.column({}, { gap: side * 0.012 }, { in: outer })
  board.write('title', set.text, face, set.size, colors.name, { in: words, lineSpacing: 1.08, letterSpacing: isWide(set.text) ? 0.04 : -0.015 })
  line(board, words, colors.name, side * 0.56, side * 0.038)
}

/** The mark in a round square, as an app has it. */
const tile: LogoForm = (board, mark) => {
  const { side, width, height } = board
  board.ground('paper')
  const outer = board.column({ x: 0, y: 0, width, height }, { align: 'center', distribute: 'center', gap: side * 0.06 })
  const size = side * 0.48
  const holder = board.row({ width: size, height: size }, { align: 'center', distribute: 'center' }, { in: outer, paint: 'main', radius: size * 0.235, name: board.given.language === 'zh' ? '底板' : 'Tile' })
  draw(board, mark, size * 0.58, null, holder, grounds(board, true))
  const words = board.column({}, { align: 'center', gap: side * 0.018 }, { in: outer })
  name(board, words, 'ink', side * 0.8, side * 0.14)
  line(board, words, 'ink', side * 0.74, side * 0.04)
}

/** The first letter in a plain figure. */
const letter = (shape: 'ellipse' | 'arch' | 'diamond'): LogoForm => (board) => {
  const { side, inside, words } = board
  board.ground('paper')
  const outer = board.column({ ...inside }, { align: 'center', distribute: 'center', gap: side * 0.055 })
  const size = side * 0.44
  const holder = board.add('frame.add', { parent: outer, name: board.given.language === 'zh' ? '图形' : 'Mark', frame: { width: size, height: size } })
  const [first = 'A'] = [...words.title.trim()]
  const shown = first.toUpperCase()
  if (shape === 'ellipse') board.circle(size / 2, size / 2, size / 2, 'main', { in: holder })
  else board.shape({ x: 0, y: 0, width: size, height: size }, 'main', { in: holder, d: shape === 'arch' ? 'M8 100V42A42 42 0 0 1 92 42V100Z' : 'M50 0L100 50L50 100L0 50Z' })
  board.circle(size * 0.84, size * (shape === 'diamond' ? 0.16 : 0.12), size * 0.1, 'accent', { in: holder })
  const inner = board.row({ x: 0, y: shape === 'arch' ? size * 0.06 : 0, width: size, height: size }, { align: 'center', distribute: 'center' }, { in: holder })
  board.add('text.add', { parent: inner, text: shown, name: board.given.language === 'zh' ? '首字' : 'First letter', ...board.display(shown), fontSize: Math.round(size * (shape === 'diamond' ? 0.44 : 0.56)), colorSwatch: board.swatch(board.on('main')), lineSpacing: 1.1 })
  const column = board.column({}, { align: 'center', gap: side * 0.018 }, { in: outer })
  name(board, column, 'ink', side * 0.8, side * 0.14)
  line(board, column, 'ink', side * 0.74, side * 0.04)
}

/** The name alone, with a dot after it. */
const word: LogoForm = (board) => {
  const { side, inside, words } = board
  board.ground('paper')
  const outer = board.column({ ...inside }, { align: 'center', distribute: 'center', gap: side * 0.03 })
  const set = board.title({ width: side * 0.74, height: side * 0.4, lines: 2, most: side * 0.26 })
  const row = board.row({}, { align: 'end', gap: set.size * 0.06 }, { in: outer })
  board.write('title', set.text, set.face, set.size, 'main', { in: row, lineSpacing: 1.06, letterSpacing: isWide(words.title) ? 0.02 : -0.03 })
  const dot = set.size * 0.2
  const low = board.column({}, { pad: { bottom: set.size * 0.2 } }, { in: row })
  board.shape({ width: dot, height: dot }, 'accent', { in: low, preset: 'ellipse', name: board.given.language === 'zh' ? '圆点' : 'Dot' })
  line(board, outer, 'ink', side * 0.74, side * 0.038)
}

/** The name between two lines in a ring, as on a stamp. */
const stamp: LogoForm = (board, mark) => {
  const { width, height, side } = board
  board.ground('paper')
  const middle = { x: width / 2, y: height / 2 }
  const rim = (radius: number, thick: number) => board.circle(middle.x, middle.y, radius, null, { strokeSwatch: board.swatch('main'), stroke: { width: thick, color: { rgb: board.given.look.colors.main } }, name: board.given.language === 'zh' ? '圆环' : 'Ring' })
  rim(side * 0.4, side * 0.014)
  rim(side * 0.372, side * 0.004)
  const across = side * 0.62
  const outer = board.column({ x: middle.x - across / 2, y: middle.y - side * 0.32, width: across, height: side * 0.64 }, { align: 'center', distribute: 'center', gap: side * 0.026 })
  draw(board, mark, side * 0.19, null, outer, grounds(board, false))
  board.shape({ width: side * 0.42, height: side * 0.005 }, 'main', { in: outer })
  name(board, outer, 'main', across * 0.96, side * 0.14)
  board.shape({ width: side * 0.42, height: side * 0.005 }, 'main', { in: outer })
  line(board, outer, 'ink', across * 0.8, side * 0.036)
}

/** `marked` forms show a mark; the others make one of the name. */
export const LOGO_FORMS: readonly { id: string; name: { en: string; zh: string }; marked: boolean; draw: LogoForm }[] = [
  { id: 'above', name: { en: 'Mark above', zh: '图形在上' }, marked: true, draw: above(false) },
  { id: 'beside', name: { en: 'Mark beside', zh: '图形在左' }, marked: true, draw: beside(false) },
  { id: 'tile', name: { en: 'On a tile', zh: '圆角底板' }, marked: true, draw: tile },
  { id: 'letter', name: { en: 'First letter', zh: '首字' }, marked: false, draw: letter('ellipse') },
  { id: 'dark', name: { en: 'On color', zh: '深色底' }, marked: true, draw: above(true) },
  { id: 'word', name: { en: 'Name only', zh: '纯文字' }, marked: false, draw: word },
  { id: 'stamp', name: { en: 'Stamp', zh: '印章' }, marked: true, draw: stamp },
  { id: 'arch', name: { en: 'Letter in an arch', zh: '拱形首字' }, marked: false, draw: letter('arch') },
  { id: 'darkBeside', name: { en: 'Beside, on color', zh: '左图右字深底' }, marked: true, draw: beside(true) },
  { id: 'diamond', name: { en: 'Letter in a diamond', zh: '菱形首字' }, marked: false, draw: letter('diamond') },
]

/** The marks for what a person says a name is about, the fitting ones first. */
export function marksFor(about: string): readonly Mark[] {
  const said = about.toLowerCase().split(/[^\p{L}]+/u).filter(Boolean)
  const fits = (mark: Mark) => said.filter((one) => mark.about.split(', ').some((word) => word === one || (one.length > 3 && word.startsWith(one)))).length + (MARKS_ZH[mark.id] ?? '').split(' ').filter((word) => word && about.includes(word)).length
  return [...MARKS].map((mark, at) => ({ mark, at, fit: fits(mark) })).sort((one, other) => other.fit - one.fit || one.at - other.at).map(({ mark }) => mark)
}
