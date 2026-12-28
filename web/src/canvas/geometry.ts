/** Where layers lie. A place is a matrix and a size: `[a, b, c, d, x, y, width, height]`, turned and never skewed. */
import type { Box, Size } from '../design/model'

export type Point = { x: number; y: number }
export type Place = readonly [number, number, number, number, number, number, number, number]
/** Left, top, right, bottom. */
export type Edges = readonly [number, number, number, number]

/** To a hundredth of a point. */
export const tidy = (value: number): number => Math.round(value * 100) / 100

/** The point of the page that is `(x, y)` in the box at `place`. */
export const pointOf = ([a, b, c, d, left, top]: Place, x: number, y: number): Point => ({ x: a * x + c * y + left, y: b * x + d * y + top })

/** The point of the box at `place` that is `point` on the page. */
export function within([a, b, c, d, left, top]: Place, { x, y }: Point): Point {
  const [dx, dy] = [x - left, y - top]
  return { x: a * dx + b * dy, y: c * dx + d * dy }
}

export const middleOf = (place: Place): Point => pointOf(place, place[6] / 2, place[7] / 2)
/** How far it is turned, clockwise, in degrees. */
export const turnOf = ([a, b]: Place): number => (Math.atan2(b, a) * 180) / Math.PI

/** The corners, clockwise from the top left. */
export function cornersOf(place: Place): Point[] {
  const [, , , , , , width, height] = place
  return [pointOf(place, 0, 0), pointOf(place, width, 0), pointOf(place, width, height), pointOf(place, 0, height)]
}

export function edgesOf(place: Place): Edges {
  const corners = cornersOf(place)
  const [xs, ys] = [corners.map(({ x }) => x), corners.map(({ y }) => y)]
  return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)]
}

export function around(all: readonly Edges[]): Edges | null {
  if (!all.length) return null
  return all.reduce((one, other) => [Math.min(one[0], other[0]), Math.min(one[1], other[1]), Math.max(one[2], other[2]), Math.max(one[3], other[3])])
}

export const holds = (place: Place, point: Point): boolean => {
  const { x, y } = within(place, point)
  return x >= 0 && y >= 0 && x <= place[6] && y <= place[7]
}

export const meets = (one: Edges, other: Edges): boolean => one[0] <= other[2] && other[0] <= one[2] && one[1] <= other[3] && other[1] <= one[3]

export function turned({ x, y }: Point, about: Point, degrees: number): Point {
  const [sin, cos] = [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)]
  const [dx, dy] = [x - about.x, y - about.y]
  return { x: about.x + cos * dx - sin * dy, y: about.y + sin * dx + cos * dy }
}

/** An upright place on the page. */
export const upright = ([left, top, right, bottom]: Edges): Place => [1, 0, 0, 1, left, top, right - left, bottom - top]

/** The box and the turn, in what lies at `holder` on the page, of something with this middle, size and turn on the page. */
export function boxIn(holder: Place | null, middle: Point, { width, height }: Size, turn: number): { frame: Box; rotation: number } {
  const inner = holder ? within(holder, middle) : middle
  const rotation = (((turn - (holder ? turnOf(holder) : 0)) % 360) + 360) % 360
  return { frame: { x: tidy(inner.x - width / 2), y: tidy(inner.y - height / 2), width: tidy(width), height: tidy(height) }, rotation: tidy(rotation) }
}
