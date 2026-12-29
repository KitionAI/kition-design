/** Arrangements for posters, posts, covers and invitations: each draws the same words its own way, on any size. */
import type { Board } from '../board'
import { COUNT_NAMES } from '../words'
import { facts, factsHeight, head, pill, tiles } from './parts'

const zh = (board: Board) => board.given.language === 'zh'
const pictureName = (board: Board): string => (zh(board) ? '图片' : 'Picture')

/** A sun at the edge, the words below it, the facts in a bar. */
export function sunrise(board: Board): void {
  const { width, height, side, margin, body, wide, inside, words } = board
  board.ground('paper')
  const radius = wide ? height * 0.46 : side * 0.33
  const middle = wide ? { x: width - radius * 0.62, y: height * 0.36 } : { x: width - radius * 0.72, y: radius * 0.42 }
  board.circle(middle.x, middle.y, radius, 'accent', { name: zh(board) ? '太阳' : 'Sun', ignoredChecks: ['design.outside-page'] })
  board.picture({ x: middle.x - radius, y: middle.y - radius, width: 2 * radius, height: 2 * radius }, { radius, name: pictureName(board), ignoredChecks: ['design.outside-page'] })
  const room = wide ? Math.min(inside.width, width - radius * 1.62 - margin * 1.3) : inside.width
  const top = wide ? margin : middle.y + radius + margin * 0.35
  const hasBar = Boolean(words.details?.length || words.action)
  const pad = body * 1.05
  const bar = hasBar ? factsHeight(board, room - 2 * pad, body, wide ? 2 : 4) + 2 * pad : 0
  const outer = board.column({ x: margin, y: top, width: room, height: height - margin - top }, { distribute: wide ? 'spaceBetween' : 'end', gap: margin * 0.55 })
  head(board, outer, { ground: 'paper', width: room, height: height - margin - top - bar - margin * 0.55, title: 'main', most: side * 0.24 })
  if (!hasBar) return
  const holder = board.row({ width: room }, { pad, gap: body, align: 'center', distribute: 'spaceBetween' }, { in: outer, paint: 'main', radius: side * 0.026 })
  const button = words.action ? board.wideness(words.action, body, board.plain(words.action)) + body * 2.6 : 0
  facts(board, holder, board.on('main'), room - 2 * pad - (button ? button + body : 0), { most: wide ? 2 : 4 })
  pill(board, holder, 'accent')
}

/** Three bands: the title, a pattern, the facts. */
export function bands(board: Board): void {
  const { width, height, margin, body, wide, inside, words } = board
  board.ground('paper')
  if (wide) {
    const art = Math.round(height / 2) * (width / height > 2.2 ? 1 : 2) * (width / height > 2.2 ? 2 : 1)
    const across = Math.min(art, width * 0.42)
    const cell = height / 2
    const columns = Math.max(1, Math.round(across / cell))
    const place = { x: width - columns * cell, y: 0, width: columns * cell, height }
    if (!board.picture(place, { name: pictureName(board) })) tiles(board, place, 'main', ['accent', 'soft', 'main'], columns, 5)
    const room = width - columns * cell - 2 * margin
    const outer = board.column({ x: margin, y: margin, width: room, height: inside.height }, { distribute: 'spaceBetween' })
    head(board, outer, { ground: 'paper', width: room, height: inside.height - factsHeight(board, room, body, 2) - body, title: 'main' })
    facts(board, outer, 'ink', room, { most: 2 })
    return
  }
  const columns = 4
  const cell = width / columns
  const rows = height / width > 1.6 ? 3 : height / width > 1.2 ? 2 : 1
  const low = Math.max(factsHeight(board, inside.width) + margin * 1.7, height * 0.16)
  const band = height - low - rows * cell
  const place = { x: 0, y: band, width, height: rows * cell }
  if (!board.picture(place, { name: pictureName(board) })) tiles(board, place, 'main', ['accent', 'soft', 'main'], columns, 3)
  board.shape({ x: 0, y: height - low, width, height: low }, 'ink')
  const outer = board.column({ x: margin, y: margin, width: inside.width, height: band - margin * 1.6 }, { distribute: 'center' })
  head(board, outer, { ground: 'paper', width: inside.width, height: band - margin * 1.6, title: 'main' })
  const foot = board.row({ x: margin, y: height - low, width: inside.width, height: low }, { align: 'center', distribute: 'spaceBetween', gap: body })
  const button = words.action ? board.wideness(words.action, body, board.plain(words.action)) + body * 2.6 : 0
  facts(board, foot, board.on('ink'), inside.width - (button ? button + body : 0))
  pill(board, foot, 'accent')
}

/** One color, and the title as large as the page. */
export function loud(board: Board): void {
  const { height, side, margin, body, inside, words, wide } = board
  board.ground('main')
  const paint = board.on('main')
  const outer = board.column({ ...inside }, { distribute: 'spaceBetween' })
  const line = Math.max(2, Math.round(side * 0.004))
  const top = board.row({ width: inside.width }, { distribute: 'spaceBetween', align: 'center' }, { in: outer })
  const [left, right] = [words.kicker ?? words.brand, words.kicker ? words.brand : undefined]
  if (left) board.write(words.kicker ? 'kicker' : 'brand', left, board.plain(left, 700), body, paint, { in: top })
  if (right) board.write('brand', right, board.plain(right, 700), body, paint, { in: top })
  const low = (words.details?.length ? factsHeight(board, inside.width, body, wide ? 1 : 3) : 0) + (words.subtitle ? body * 2.6 : 0) + margin
  const set = board.title({ width: inside.width, height: inside.height - low - body * 2.6, lines: 4 })
  board.write('title', set.text, set.face, set.size, paint, { in: outer, lineSpacing: 1.08 })
  const foot = board.column({ width: inside.width }, { gap: body * 0.8 }, { in: outer })
  board.shape({ width: inside.width, height: line }, paint, { in: foot, sizing: { horizontal: 'fill' }, name: zh(board) ? '分隔线' : 'Rule' })
  const last = board.row({ width: inside.width }, { distribute: 'spaceBetween', align: 'end', gap: body }, { in: foot })
  const button = words.action ? board.wideness(words.action, body, board.plain(words.action)) + body * 2.6 : 0
  const room = inside.width - (button ? button + body : 0)
  const column = board.column({ width: room }, { gap: body * 0.4 }, { in: last })
  if (words.subtitle) board.write('subtitle', words.subtitle, board.plain(words.subtitle), board.fits(words.subtitle, body * 1.15, room, 2), paint, { in: column, fill: true, lineSpacing: 1.4 })
  if (words.details?.length) facts(board, column, paint, room, { most: wide || height < side * 1.05 ? 1 : 3 })
  pill(board, last, board.first('main', 'accent') === 'accent' ? 'accent' : 'paper')
}

/** A card with a fine line around it, everything in the middle. */
export function invitation(board: Board): void {
  const { width, height, side, margin, words, tall } = board
  board.ground('main')
  const edge = margin * 0.7
  const card = { x: edge, y: edge, width: width - 2 * edge, height: height - 2 * edge }
  board.shape(card, 'paper', { radius: side * 0.02, name: zh(board) ? '卡片' : 'Card' })
  const inner = edge + side * 0.022
  board.shape({ x: inner, y: inner, width: width - 2 * inner, height: height - 2 * inner }, null, { radius: side * 0.012, strokeSwatch: board.swatch('accent'), stroke: { width: Math.max(1.5, side * 0.002), color: { rgb: board.given.look.colors.accent } }, name: zh(board) ? '细线' : 'Fine line' })
  const pad = inner + margin * 0.75
  const room = { width: width - 2 * pad, height: height - 2 * pad }
  if (!tall) board.settle(room.height - margin, room.width)
  const { body } = board
  const outer = board.column({ x: pad, y: pad, ...room }, { align: 'center', distribute: 'center', gap: margin * (tall ? 0.62 : 0.4) })
  const low = factsHeight(board, room.width, body, 3) + (words.action ? body * 2.4 : 0) + margin * (tall ? 2.2 : 1.3)
  if (tall) flower(board, outer, side * 0.1)
  head(board, outer, { ground: 'paper', width: room.width, height: room.height - low - (tall ? side * 0.1 : 0), align: 'center', title: 'main', most: side * 0.2 })
  board.shape({ width: side * 0.08, height: Math.max(2, side * 0.003) }, 'accent', { in: outer, name: zh(board) ? '短线' : 'Short rule' })
  facts(board, outer, 'ink', room.width, { align: 'center', most: 3 })
  pill(board, outer, 'main')
}

/** A small flower of eight leaves. */
function flower(board: Board, parent: string, size: number): void {
  const holder = board.add('frame.add', { parent, frame: { width: size, height: size }, name: zh(board) ? '花' : 'Flower' })
  for (let at = 0; at < 4; at += 1) board.shape({ x: size * 0.4, y: 0, width: size * 0.2, height: size }, 'accent', { in: holder, preset: 'ellipse', rotation: at * 45 })
  board.circle(size / 2, size / 2, size * 0.09, 'paper', { in: holder })
}

/** The title in a colored label over the rest of it. */
export function label(board: Board): void {
  const { width, height, side, margin, body, inside, words, wide } = board
  board.ground('paper')
  const paint = board.on('paper')
  const radius = side * (wide ? 0.34 : 0.4)
  board.circle(width - radius * 0.35, height - radius * 0.2, radius, 'soft', { ignoredChecks: ['design.outside-page'], name: zh(board) ? '圆' : 'Circle' })
  // Beside the facts, which take up to seven tenths of the width.
  board.circle(width - radius * 0.62, height - radius * 0.02, radius * 0.4, 'accent', { ignoredChecks: ['design.outside-page'], name: zh(board) ? '小圆' : 'Small circle' })
  const low = factsHeight(board, inside.width * 0.7, body, wide ? 2 : 4) + margin
  const outer = board.column({ ...inside }, { distribute: 'spaceBetween' })
  const set = board.title({ width: inside.width * 0.94, height: inside.height - low - body * (wide ? 2.6 : 6), lines: 3, most: side * 0.2 })
  const [first = '', ...rest] = set.text.split('\n')
  const top = board.column({ width: inside.width }, { gap: set.size * 0.16 }, { in: outer })
  // On a flat page the title is not large, and nothing over or under it may be larger.
  const [over, under] = [Math.min(body, set.size * 0.5), Math.min(body * 1.25, set.size * 0.62)]
  if (words.kicker) board.write('kicker', words.kicker, board.plain(words.kicker, 700), over, paint, { in: top })
  const lit = board.row({}, { pad: { left: set.size * 0.2, right: set.size * 0.2, top: set.size * 0.04, bottom: set.size * 0.1 } }, { in: top, paint: 'main', radius: set.size * 0.14, name: zh(board) ? '标签' : 'Label' })
  board.write('title', first, set.face, set.size, board.on('main'), { in: lit, lineSpacing: 1.12 })
  if (rest.length) board.write('title', rest.join('\n'), set.face, set.size, paint, { in: top, lineSpacing: 1.12, name: zh(board) ? '标题 2' : 'Title 2' })
  if (words.subtitle) board.write('subtitle', words.subtitle, board.plain(words.subtitle), board.fits(words.subtitle, under, inside.width, 2), paint, { in: top, fill: true, lineSpacing: 1.45 })
  const foot = board.column({ width: inside.width * 0.7 }, { gap: body * 0.7 }, { in: outer })
  facts(board, foot, paint, inside.width * 0.7, { most: wide ? 2 : 4 })
  pill(board, foot, 'main')
}

/** Hills in the colors of the look, and the words in the sky. */
export function hills(board: Board): void {
  const { width, height, side, margin, body, inside, words, wide } = board
  board.ground('soft')
  board.circle(width * 0.78, height * (wide ? 0.3 : 0.5), side * 0.12, 'accent', { name: zh(board) ? '太阳' : 'Sun' })
  const hill = (top: number, paint: 'main' | 'accent' | 'ink', d: string, opacity = 1) => board.shape({ x: 0, y: height * top, width, height: height * (1 - top) }, paint, { d, view: [1000, 400], opacity, name: zh(board) ? '山' : 'Hill' })
  hill(0.52, 'main', 'M0 210C140 90 260 60 400 150C520 226 640 210 760 110C860 30 940 40 1000 80V400H0Z', 0.45)
  hill(0.62, 'main', 'M0 120C160 40 300 60 450 150C620 250 800 220 1000 90V400H0Z')
  hill(0.78, 'ink', 'M0 60C220 160 420 170 620 100C780 44 900 40 1000 70V400H0Z')
  const outer = board.column({ x: margin, y: margin, width: wide ? inside.width * 0.62 : inside.width, height: height * (wide ? 0.6 : 0.46) }, { gap: margin * 0.4 })
  head(board, outer, { ground: 'soft', width: wide ? inside.width * 0.62 : inside.width, height: height * (wide ? 0.44 : 0.32), title: board.first('soft', 'main'), most: side * 0.2 })
  const foot = board.row({ x: margin, y: height * 0.84, width: inside.width, height: height * 0.16 - margin * 0.4 }, { align: 'center', distribute: 'spaceBetween', gap: body })
  const button = words.action ? board.wideness(words.action, body, board.plain(words.action)) + body * 2.6 : 0
  facts(board, foot, board.on('ink'), inside.width - (button ? button + body : 0), { most: wide ? 1 : 2 })
  pill(board, foot, 'accent')
}

/** A number that is the message: a price, a share, a date. */
export function figure(board: Board): void {
  const { width, height, side, margin, body, inside, words, wide } = board
  const number = words.figure ?? words.title
  board.ground('accent')
  const paint = board.on('accent')
  const burst = Array.from({ length: 32 }, (_, at) => {
    const [turn, radius] = [(at * Math.PI) / 16, at % 2 ? 42 : 50]
    return `${at ? 'L' : 'M'}${(50 + radius * Math.sin(turn)).toFixed(2)} ${(50 - radius * Math.cos(turn)).toFixed(2)}`
  }).join('')
  const said = factsHeight(board, inside.width, body, 2)
  const button = words.action ? body * 2.6 : 0
  const set = board.title({ width: wide ? inside.width * 0.52 : inside.width, height: wide ? inside.height * 0.55 : height * 0.17, lines: 2, most: side * 0.16 })
  const above = margin + set.size * 1.1 * set.text.split('\n').length + (words.subtitle ? body * 2.3 : 0) + body * 0.6
  const below = margin * 0.8 + said + button + (said && button ? body * 0.6 : 0) + body * 0.6
  const across = wide ? height * 0.98 : Math.min(width * 0.9, height - above - below)
  const middle = wide ? { x: width - margin - across * 0.46, y: height / 2 } : { x: width / 2, y: above + (height - above - below) / 2 }
  board.shape({ x: middle.x - across / 2, y: middle.y - across / 2, width: across, height: across }, 'main', { d: `${burst}Z`, rotation: 6, name: zh(board) ? '星芒' : 'Burst' })
  const face = board.display(number)
  const size = Math.min((across * 0.68) / board.wideness(number, 1, face), across * 0.42)
  const badge = board.column({ x: middle.x - across / 2, y: middle.y - across / 2, width: across, height: across }, { align: 'center', distribute: 'center', gap: body * 0.1 }, { name: zh(board) ? '数字' : 'Number' })
  if (words.kicker) board.write('kicker', words.kicker, board.plain(words.kicker, 700), body * 1.1, board.on('main'), { in: badge })
  board.write('figure', number, face, size, board.on('main'), { in: badge, lineSpacing: 1.05 })
  const room = wide ? middle.x - across / 2 - margin * 1.2 : inside.width
  const top = board.column({ x: margin, y: margin, width: room, height: wide ? inside.height : middle.y - across / 2 - margin }, { distribute: wide ? 'center' : 'start', align: wide ? 'start' : 'center', gap: body * 0.5 })
  const centered = wide ? {} : { align: 'center' }
  board.write('title', set.text, set.face, set.size, paint, { in: top, lineSpacing: 1.1, ...centered })
  if (words.subtitle) board.write('subtitle', words.subtitle, board.plain(words.subtitle), board.fits(words.subtitle, body * 1.15, room, 2), paint, { in: top, fill: true, lineSpacing: 1.4, ...centered })
  const foot = wide ? top : board.column({ x: margin, y: middle.y + across / 2, width: inside.width, height: height - margin * 0.8 - middle.y - across / 2 }, { align: 'center', distribute: 'end', gap: body * 0.6 })
  facts(board, foot, paint, room, { align: wide ? 'left' : 'center', most: 2 })
  pill(board, foot, 'ink')
}

/** The title and numbered points. */
export function list(board: Board): void {
  const { height, side, margin, body, inside, words, wide } = board
  board.ground('paper')
  const points = (words.details ?? []).slice(0, wide ? 4 : 6)
  const tab = side * 0.16
  board.shape({ x: 0, y: 0, width: board.width, height: Math.max(8, side * 0.018) }, 'main', { name: zh(board) ? '色条' : 'Bar' })
  const [left, right] = wide ? [inside.width * 0.44, inside.width * 0.5] : [inside.width, inside.width]
  const above = wide ? inside.height : inside.height * (points.length > 4 ? 0.34 : 0.42)
  const upper = board.column({ x: margin, y: margin * 1.1, width: left, height: above }, { distribute: wide ? 'spaceBetween' : 'start', gap: body })
  head(board, upper, { ground: 'paper', width: left, height: above - (words.action && wide ? body * 3 : 0), title: 'main' })
  if (wide) pill(board, upper, 'accent')
  const start = wide ? margin : margin * 1.1 + above + body * 0.4
  const end = height - margin - (words.action && !wide ? body * 2.8 : 0)
  const row = Math.min((end - start) / Math.max(1, points.length), side * 0.17)
  const size = Math.min(body * 1.15, row * 0.36)
  const lower = board.column({ x: wide ? board.width - margin - right : margin, y: start, width: right, height: end - start }, { distribute: wide ? 'center' : 'start' }, { name: zh(board) ? '要点' : 'Points' })
  for (const [at, point] of points.entries()) {
    const line = board.row({ width: right, height: row }, { align: 'center', gap: size * 0.9 }, { in: lower, name: `${zh(board) ? '第' : 'Point '}${at + 1}${zh(board) ? '条' : ''}` })
    const dot = Math.min(row * 0.62, tab * 0.7)
    const mark = board.row({ width: dot, height: dot }, { align: 'center', distribute: 'center' }, { in: line, paint: at % 2 ? 'soft' : 'accent', radius: dot / 2, name: zh(board) ? '序号' : 'Count' })
    board.add('text.add', { parent: mark, text: String(at + 1), name: COUNT_NAMES[board.given.language], fontFamily: 'Inter', fontWeight: 800, fontSize: Math.round(dot * 0.46), colorSwatch: board.swatch(board.on(at % 2 ? 'soft' : 'accent')) })
    board.write('detail', point, board.plain(point), board.fits(point, size, right - dot - size, 2), 'ink', { in: line, fill: true, lineSpacing: 1.35 })
  }
  if (!wide && words.action) {
    const foot = board.row({ x: margin, y: height - margin - body * 1.9, width: inside.width }, { distribute: 'spaceBetween', align: 'center' })
    pill(board, foot, 'main')
    if (words.brand) board.write('brand', words.brand, board.plain(words.brand, 700), body, 'ink', { in: foot })
  }
}

/** Words someone said. */
export function quote(board: Board): void {
  const { height, side, margin, body, inside, words } = board
  board.ground('soft')
  const paint = board.on('soft')
  const mark = 'M8 100V58C8 26 24 6 46 0V18C36 22 30 32 30 44H46V100ZM56 100V58C56 26 72 6 94 0V18C84 22 78 32 78 44H94V100Z'
  const across = side * 0.2
  board.shape({ x: margin, y: margin, width: across, height: across * 0.8 }, board.first('soft', 'accent', 'main') === 'accent' ? 'accent' : 'main', { d: mark, name: zh(board) ? '引号' : 'Quote mark' })
  const top = margin + across * 0.8 + margin * 0.5
  const low = body * 3.4
  const set = board.title({ width: inside.width, height: height - margin - top - low, lines: 5, most: side * 0.13 })
  const outer = board.column({ x: margin, y: top, width: inside.width, height: height - margin - top }, { distribute: 'spaceBetween' })
  board.write('title', set.text, set.face, set.size, paint, { in: outer, lineSpacing: 1.28 })
  const foot = board.row({ width: inside.width }, { gap: body * 0.8, align: 'center' }, { in: outer })
  board.shape({ width: side * 0.07, height: Math.max(2, side * 0.004) }, 'main', { in: foot, name: zh(board) ? '短线' : 'Short rule' })
  const said = words.brand ?? words.subtitle ?? words.details?.[0]
  if (said) board.write(words.brand ? 'brand' : 'subtitle', said, board.plain(said, 700), body, paint, { in: foot })
}

/** An arch, as of a door, with the words in it. */
export function arch(board: Board): void {
  const { width, height, side, margin, words, wide } = board
  board.ground('soft')
  const across = wide ? Math.min(width * 0.66, height * 1.5) : width * 0.8
  const [left, top] = [(width - across) / 2, wide ? height * 0.07 : height * 0.075]
  const down = height - top
  const door = (inset: number) => {
    const [w, h] = [across - 2 * inset, down - inset]
    const rise = Math.min(w / 2, wide ? h * 0.5 : w / 2)
    return { rect: { x: left + inset, y: top + inset, width: w, height: h }, view: [w, h] as const, d: `M0 ${h}V${rise}A${w / 2} ${rise} 0 0 1 ${w} ${rise}V${h}Z` }
  }
  const [outerDoor, innerDoor] = [door(0), door(side * 0.022)]
  board.shape(outerDoor.rect, 'accent', { d: outerDoor.d, view: outerDoor.view, name: zh(board) ? '拱门边' : 'Arch edge' })
  board.shape(innerDoor.rect, 'paper', { d: innerDoor.d, view: innerDoor.view, name: zh(board) ? '拱门' : 'Arch' })
  const room = across * (wide ? 0.66 : 0.74)
  const start = top + (wide ? height * 0.12 : across * 0.24)
  const flowers = height / width > 1.2
  board.settle(height - start - margin * (wide ? 0.5 : 1) - (flowers ? side * 0.16 : 0), room)
  const { body } = board
  const outer = board.column({ x: (width - room) / 2, y: start, width: room, height: height - start - margin * (wide ? 0.5 : 1) }, { align: 'center', distribute: 'center', gap: body * (wide ? 0.5 : 1.1) })
  const low = factsHeight(board, room, body, wide ? 2 : 3) + (words.action ? body * 2.4 : 0) + body * (wide ? 1 : 3)
  if (flowers) flower(board, outer, side * 0.09)
  head(board, outer, { ground: 'paper', width: room, height: height - start - margin * (wide ? 0.5 : 1) - low - (flowers ? side * 0.09 : 0), align: 'center', title: 'main', most: side * 0.19 })
  facts(board, outer, 'ink', room, { align: 'center', most: wide ? 2 : 3 })
  pill(board, outer, 'main')
}

/** Plain figures over the words. */
export function blocks(board: Board): void {
  const { width, height, margin, body, wide, words } = board
  board.ground('main')
  const paint = board.on('main')
  const columns = wide ? 2 : 3
  const cell = wide ? height / 2 : width / 3
  const rows = wide ? 2 : height / width > 1.2 ? 2 : 1
  const place = wide ? { x: 0, y: 0, width: 2 * cell, height } : { x: 0, y: 0, width, height: rows * cell }
  if (!board.picture(place, { name: pictureName(board) })) tiles(board, place, 'main', ['paper', 'accent', 'soft'], columns, wide ? 11 : 8)
  const start = wide ? { x: 2 * cell + margin, y: margin } : { x: margin, y: rows * cell + margin * 0.8 }
  const room = { width: width - margin - start.x, height: height - margin - start.y }
  const outer = board.column({ ...start, ...room }, { distribute: 'spaceBetween' })
  const low = factsHeight(board, room.width, body, wide ? 2 : 3) + body
  head(board, outer, { ground: 'main', width: room.width, height: room.height - low, title: paint, kicker: board.first('main', 'accent') })
  const foot = board.row({ width: room.width }, { distribute: 'spaceBetween', align: 'end', gap: body }, { in: outer })
  const button = words.action ? board.wideness(words.action, body, board.plain(words.action)) + body * 2.6 : 0
  facts(board, foot, paint, room.width - (button ? button + body : 0), { most: wide ? 2 : 3 })
  pill(board, foot, 'paper')
}

/** The picture behind everything, darker where the words are. */
export function photo(board: Board): void {
  const { width, height, side, margin, body, inside, wide, words } = board
  board.ground('ink')
  board.picture({ x: 0, y: 0, width, height }, { name: pictureName(board) })
  const room = wide ? inside.width * 0.58 : inside.width
  const low = factsHeight(board, room, body, 3) + (words.action ? body * 2.6 : 0) + body * 1.4
  // Dark enough for white letters from where the words begin, on any picture.
  const set = board.title({ width: room, height: Math.min(inside.height - low, height * 0.55), most: side * 0.17 })
  const begins = Math.max(0.12, 1 - (margin + low + set.size * 1.12 * set.text.split('\n').length + body * (words.subtitle ? 5 : 2.4)) / height)
  const dark = (position: number, alpha: number) => ({ position, color: { rgb: '#000000', alpha } })
  board.add('shape.add', {
    parent: board.given.page,
    name: zh(board) ? '压暗' : 'Shade',
    frame: { x: 0, y: 0, width, height },
    fill: { gradient: wide ? { angle: 0, stops: [dark(0, 0.76), dark(0.55, 0.64), dark(1, 0.08)] } : { angle: 90, stops: [dark(0, 0.06), dark(begins * 0.55, 0.12), dark(begins, 0.6), dark(1, 0.8)] } },
  })
  const outer = board.column({ x: margin, y: margin, width: room, height: inside.height }, { distribute: 'end', gap: body * 0.9 })
  const white = { color: { rgb: '#FFFFFF' }, colorSwatch: undefined }
  const at = board.steps.length
  head(board, outer, { ground: 'ink', width: room, height: Math.min(inside.height - low, height * 0.55), most: side * 0.17 })
  facts(board, outer, board.on('ink'), room, { most: 3 })
  // Words on a picture are white whatever the look is.
  for (const step of board.steps.slice(at)) if (step.command === 'text.add') Object.assign(step.params, white)
  pill(board, outer, 'accent')
}

/** The picture in a window, the words below or beside it. */
export function gallery(board: Board): void {
  const { width, height, side, margin, body, inside, wide, words } = board
  board.ground('paper')
  const edge = margin * 0.6
  const view = wide ? { x: width * 0.52, y: edge, width: width * 0.48 - edge, height: height - 2 * edge } : { x: edge, y: edge, width: width - 2 * edge, height: height * (board.tall ? 0.54 : 0.48) }
  board.shape(view, 'soft', { radius: side * 0.03, name: zh(board) ? '图片底' : 'Picture ground' })
  board.picture(view, { radius: side * 0.03, name: pictureName(board) })
  const start = wide ? { x: margin, y: margin } : { x: margin, y: view.y + view.height + margin * 0.6 }
  const room = { width: wide ? view.x - margin * 1.7 : inside.width, height: height - margin - start.y }
  const outer = board.column({ ...start, ...room }, { distribute: 'spaceBetween' })
  const low = factsHeight(board, room.width, body, wide ? 2 : 3) + body
  head(board, outer, { ground: 'paper', width: room.width, height: room.height - low, title: 'main', most: side * 0.15 })
  const foot = board.row({ width: room.width }, { distribute: 'spaceBetween', align: 'end', gap: body }, { in: outer })
  const button = words.action ? board.wideness(words.action, body, board.plain(words.action)) + body * 2.6 : 0
  facts(board, foot, 'ink', room.width - (button ? button + body : 0), { most: wide ? 2 : 3 })
  pill(board, foot, 'accent')
}
