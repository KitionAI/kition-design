/** Outlines written short, with arcs and straight runs, as the engine keeps them: moves, lines, curves and closes. */

type Point = readonly [number, number]
const told = (...numbers: number[]): string => numbers.map((one) => String(Math.round(one * 1000) / 1000)).join(' ')

/** An arc of an ellipse, not turned, as curves of a quarter at most (SVG 2, B.2.4). */
function arc([x1, y1]: Point, rx: number, ry: number, large: boolean, sweep: boolean, [x2, y2]: Point): string {
  const [dx, dy] = [(x1 - x2) / 2, (y1 - y2) / 2]
  const over = Math.sqrt((dx / rx) ** 2 + (dy / ry) ** 2)
  const [a, b] = over > 1 ? [rx * over, ry * over] : [rx, ry]
  const below = (a * dy) ** 2 + (b * dx) ** 2
  const far = (large === sweep ? -1 : 1) * Math.sqrt(Math.max(0, ((a * b) ** 2 - below) / (below || 1)))
  const [ox, oy] = [(far * a * dy) / b, (-far * b * dx) / a]
  const [cx, cy] = [ox + (x1 + x2) / 2, oy + (y1 + y2) / 2]
  const from = Math.atan2((dy - oy) / b, (dx - ox) / a)
  let turn = Math.atan2((-dy - oy) / b, (-dx - ox) / a) - from
  if (sweep && turn < 0) turn += 2 * Math.PI
  if (!sweep && turn > 0) turn -= 2 * Math.PI
  const count = Math.max(1, Math.ceil(Math.abs(turn) / (Math.PI / 2) - 1e-9))
  const step = turn / count
  const pull = (4 / 3) * Math.tan(step / 4)
  let out = ''
  for (let at = 0; at < count; at += 1) {
    const [one, other] = [from + at * step, from + (at + 1) * step]
    out += `C${told(cx + a * (Math.cos(one) - pull * Math.sin(one)), cy + b * (Math.sin(one) + pull * Math.cos(one)), cx + a * (Math.cos(other) + pull * Math.sin(other)), cy + b * (Math.sin(other) - pull * Math.cos(other)), cx + a * Math.cos(other), cy + b * Math.sin(other))}`
  }
  return out
}

/** `short` has the absolute commands M, L, H, V, C, Q, A and Z. */
export function outline(short: string): string {
  let [x, y, startX, startY] = [0, 0, 0, 0]
  let out = ''
  for (const [, letter = '', rest = ''] of short.matchAll(/([MLHVCQAZ])([^MLHVCQAZ]*)/g)) {
    const numbers = [...rest.matchAll(/-?\d*\.?\d+/g)].map(([number]) => Number(number))
    const take = { M: 2, L: 2, H: 1, V: 1, C: 6, Q: 4, A: 7, Z: 0 }[letter] ?? 0
    if (letter === 'Z') {
      out += 'Z'
      ;[x, y] = [startX, startY]
      continue
    }
    for (let at = 0; at + take <= numbers.length; at += take) {
      const now = numbers.slice(at, at + take)
      const before: Point = [x, y]
      if (letter === 'H') x = now[0] ?? x
      else if (letter === 'V') y = now[0] ?? y
      else [x, y] = now.slice(-2) as [number, number]
      if (letter === 'M' && at === 0) {
        ;[startX, startY] = [x, y]
        out += `M${told(x, y)}`
      } else if (letter === 'C' || letter === 'Q') out += `${letter}${told(...now)}`
      else if (letter === 'A') out += arc(before, now[0] ?? 1, now[1] ?? 1, now[3] === 1, now[4] === 1, [x, y])
      else out += `L${told(x, y)}`
    }
  }
  return out
}
