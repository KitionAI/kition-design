/** The handles of what is chosen, on the screen, and what a press there takes hold of. */
import { pointOf, turnOf, type Place, type Point } from './geometry'

/** Which corner or side: 0, a half or 1 of the way from left to right and from top to bottom. */
export type Handle = { x: 0 | 0.5 | 1; y: 0 | 0.5 | 1 }
export type Grip = { kind: 'size'; handle: Handle } | { kind: 'turn' }

const CORNERS: readonly Handle[] = [
  { x: 0, y: 0 },
  { x: 1, y: 0 },
  { x: 1, y: 1 },
  { x: 0, y: 1 },
]
const SIDES: readonly Handle[] = [
  { x: 0.5, y: 0 },
  { x: 1, y: 0.5 },
  { x: 0.5, y: 1 },
  { x: 0, y: 0.5 },
]

/** How near a press has to be, in pixels. */
const NEAR = 9
/** How far over the box the handle to turn it is. */
const OVER = 26
/** A side shorter than this has no handle in its middle. */
const ROOM = 34

/** The handles that something of these ways to be sized has, `place` being on the screen. */
export function handlesOf(place: Place, ways: { corners: boolean; wide: boolean; high: boolean }): Handle[] {
  const [, , , , , , width, height] = place
  return [...(ways.corners ? CORNERS : []), ...SIDES.filter(({ x }) => (x === 0.5 ? ways.high && width >= ROOM : ways.wide && height >= ROOM))]
}

export const handleAt = (place: Place, { x, y }: Handle): Point => pointOf(place, x * place[6], y * place[7])
export const turnerAt = (place: Place): Point => pointOf(place, place[6] / 2, -OVER)

/** What a press at `point` takes hold of; none when it is on none of the handles. */
export function gripAt(place: Place, handles: readonly Handle[], turns: boolean, point: Point): Grip | null {
  const far = (at: Point) => Math.hypot(at.x - point.x, at.y - point.y)
  if (turns && far(turnerAt(place)) <= NEAR) return { kind: 'turn' }
  const near = handles.map((handle) => ({ handle, far: far(handleAt(place, handle)) })).filter((one) => one.far <= NEAR)
  const best = near.sort((one, other) => one.far - other.far)[0]
  return best ? { kind: 'size', handle: best.handle } : null
}

/** The cursor over a handle of something that is turned. */
export function cursorOf(place: Place, { x, y }: Handle): string {
  const degrees = (Math.atan2(y - 0.5, x - 0.5) * 180) / Math.PI + turnOf(place)
  const names = ['ew-resize', 'nwse-resize', 'ns-resize', 'nesw-resize'] as const
  return names[((Math.round(degrees / 45) % 4) + 4) % 4] ?? 'default'
}
