/** Arrangements for business cards: a name, what someone does, and how to reach them. */
import type { Board } from '../board'
import { tiles } from './parts'

const said = ({ words }: Board) => ({ role: words.subtitle ?? words.kicker, lines: (words.details ?? []).slice(0, 4) })

function reach(board: Board, parent: string, paint: 'ink' | 'paper', width: number, size: number): void {
  const { lines } = said(board)
  const holder = board.column({ width }, { gap: size * 0.35 }, { in: parent })
  for (const line of lines) board.write('detail', line, board.plain(line), board.fits(line, size, width, 1), paint, { in: holder })
}

/** The name large, everything at the left, much left free. */
export function cardPlain(board: Board): void {
  const { height, inside, side, margin } = board
  board.ground('paper')
  const { role } = said(board)
  board.shape({ x: 0, y: 0, width: side * 0.03, height }, 'main', { name: board.given.language === 'zh' ? '色条' : 'Bar' })
  const outer = board.column({ x: margin * 1.3, y: margin, width: inside.width, height: inside.height }, { distribute: 'spaceBetween' })
  const top = board.column({ width: inside.width }, { gap: side * 0.02 }, { in: outer })
  const set = board.title({ width: inside.width * 0.72, height: side * 0.22, lines: 1, most: side * 0.15 })
  board.write('title', set.text, set.face, set.size, 'main', { in: top, lineSpacing: 1.2 })
  if (role) board.write('subtitle', role, board.plain(role), board.fits(role, side * 0.052, inside.width, 1), 'ink', { in: top })
  reach(board, outer, 'ink', inside.width, side * 0.05)
}

/** Everything in the middle on the main color. */
export function cardCenter(board: Board): void {
  const { inside, side } = board
  board.ground('main')
  const { role, lines } = said(board)
  const paint = board.on('main')
  const outer = board.column({ ...inside }, { align: 'center', distribute: 'center', gap: side * 0.045 })
  const set = board.title({ width: inside.width * 0.8, height: side * 0.26, lines: 1, most: side * 0.17 })
  board.write('title', set.text, set.face, set.size, paint, { in: outer, lineSpacing: 1.2 })
  if (role) board.write('subtitle', role, board.plain(role), board.fits(role, side * 0.052, inside.width, 1), paint, { in: outer })
  board.shape({ width: side * 0.12, height: Math.max(2, side * 0.006) }, 'accent', { in: outer })
  const last = lines.join('  ·  ')
  if (last) board.write('detail', last, board.plain(last), board.fits(last, side * 0.044, inside.width, 1), paint, { in: outer })
}

/** A pattern at the right, the words at the left. */
export function cardPattern(board: Board): void {
  const { width, height, inside, side, margin } = board
  board.ground('paper')
  const cell = height / 3
  tiles(board, { x: width - 2 * cell, y: 0, width: 2 * cell, height }, 'main', ['accent', 'soft', 'main'], 2, 4)
  const room = width - 2 * cell - 2 * margin
  const { role } = said(board)
  const outer = board.column({ x: margin, y: margin, width: room, height: inside.height }, { distribute: 'spaceBetween' })
  const top = board.column({ width: room }, { gap: side * 0.02 }, { in: outer })
  const set = board.title({ width: room, height: side * 0.3, lines: 2, most: side * 0.13 })
  board.write('title', set.text, set.face, set.size, 'main', { in: top, lineSpacing: 1.15 })
  if (role) board.write('subtitle', role, board.plain(role), board.fits(role, side * 0.05, room, 2), 'ink', { in: top, fill: true })
  reach(board, outer, 'ink', room, side * 0.046)
}
