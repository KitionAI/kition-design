/**
 * What a drag makes of the layers it took hold of, as commands: worked out from where they were when it
 * began, so each value stands alone and takes the place of the one before.
 */
import { laidOutBy, outermost, type Design, type Layer } from '../design/model'
import type { PageView } from '../design/pages'
import type { Step } from '../openDesign'
import { around, boxIn, edgesOf, middleOf, pointOf, tidy, turnOf, turned, within, type Edges, type Place, type Point } from './geometry'
import type { Handle } from './handles'

/** A layer as it was when a drag began. */
export type Taken = {
  layer: Layer
  place: Place
  /** Where what it lies in lies; `null` for the page. */
  holder: Place | null
  /** The frame that says where it lies. */
  laidOut: Layer | null
}

export function take(design: Design, view: PageView, ids: readonly string[]): Taken[] {
  return outermost(design, ids).flatMap((layer) => {
    const place = view.frames[layer.id]
    return place ? [{ layer, place, holder: view.frames[layer.parent] ?? null, laidOut: laidOutBy(design, layer) }] : []
  })
}

const holdsWords = ({ kind, layers }: Layer): boolean => kind === 'text' || layers.some(holdsWords)

/**
 * What a hand moves. The rows and columns that only set the words of a design are not in its way: `steps` takes
 * apart those around what moves, and all that was in them stays where it is. A button goes with its words. In a
 * row of other things, and in one that is seen itself, a drag changes the order.
 */
export function freed(design: Design, view: PageView, taken: readonly Taken[]): { steps: Step[]; taken: Taken[] } {
  const [apart, moved] = [new Set<string>(), new Map<string, Taken>()]
  for (const one of taken) {
    let { layer } = one
    for (let holder = laidOutBy(design, layer); holder && !view.plain.has(holder.id) && holder.layers.filter(({ hidden }) => !hidden).length === 1; holder = laidOutBy(design, layer)) layer = holder
    const rows: Layer[] = []
    for (let holder = laidOutBy(design, layer); holder && view.plain.has(holder.id); holder = laidOutBy(design, holder)) rows.unshift(holder)
    const [outer] = rows
    const loose = outer && !laidOutBy(design, outer) && !rows.some(({ locked }) => locked) && holdsWords(outer) ? outer : null
    if (loose) for (const { id } of rows) apart.add(id)
    const place = view.frames[layer.id]
    if (place) moved.set(layer.id, loose ? { layer, place, holder: view.frames[loose.parent] ?? null, laidOut: null } : { ...one, layer, place, holder: view.frames[layer.parent] ?? null, laidOut: laidOutBy(design, layer) })
  }
  return { steps: [...apart].map((id) => ({ command: 'arrange.ungroup', params: { ids: [id] } })), taken: [...moved.values()] }
}

/** A layer taken out of the row or the column it lies in, up to what does not lay out its layers: where it is then. */
export function takenOut(design: Design, view: PageView, one: Taken): { steps: Step[]; taken: Taken } | null {
  let outer = one.laidOut
  for (let holder = outer; holder; holder = laidOutBy(design, holder)) outer = holder
  if (!outer) return null
  return { steps: [{ command: 'layer.move', params: { ids: [one.layer.id], parent: outer.parent } }], taken: { ...one, holder: view.frames[outer.parent] ?? null, laidOut: null } }
}

/** The outlines that have no height: a line is its box. */
export const isLine = ({ kind, frame }: Layer): boolean => kind === 'shape' && frame.height === 0

/** The ways a layer can be sized by hand. */
export function waysOf(taken: readonly Taken[]): { corners: boolean; wide: boolean; high: boolean } {
  const one = taken[0]
  if (!one || taken.length > 1) return { corners: taken.length > 1 && taken.every(({ laidOut }) => !laidOut), wide: false, high: false }
  const { kind } = one.layer
  if (isLine(one.layer)) return { corners: false, wide: true, high: false }
  return { corners: true, wide: kind !== 'group' && kind !== 'code', high: kind !== 'group' && kind !== 'code' && kind !== 'text' }
}

const setBox = (id: string, frame: Record<string, number>, more: Record<string, unknown> = {}): Step => ({ command: 'layer.set', params: { ids: [id], frame, ...more } })

export function movedBy(taken: readonly Taken[], by: Point): Step[] {
  return taken
    .filter(({ laidOut }) => !laidOut)
    .map(({ layer, place, holder }) => {
      const middle = middleOf(place)
      const { frame } = boxIn(holder, { x: middle.x + by.x, y: middle.y + by.y }, { width: place[6], height: place[7] }, turnOf(place))
      return setBox(layer.id, { x: frame.x, y: frame.y })
    })
}

/** Copies the layers, each as far from its original as the hand went. */
export function copiedBy(taken: readonly Taken[], by: Point): Step {
  const holder = taken[0]?.holder ?? null
  const [from, to] = holder ? [within(holder, { x: 0, y: 0 }), within(holder, by)] : [{ x: 0, y: 0 }, by]
  return { command: 'edit.duplicate', params: { ids: taken.map(({ layer }) => layer.id), offset: { x: tidy(to.x - from.x), y: tidy(to.y - from.y) } } }
}

/**
 * The place in its row or column of a layer whose middle is at `point`; `null` when it is where it was.
 * `beside` are the others there and it, from back to front, as they were.
 */
export function placeAmong(one: Taken, beside: readonly { id: string; place: Place }[], point: Point): number | null {
  if (!one.laidOut) return null
  const along = ({ x, y }: Point) => (one.laidOut?.direction === 'vertical' ? y : x)
  const spot = (at: Point) => along(one.holder ? within(one.holder, at) : at)
  const others = beside.filter(({ id }) => id !== one.layer.id)
  const index = others.filter(({ place }) => spot(middleOf(place)) < spot(point)).length
  return index === beside.findIndex(({ id }) => id === one.layer.id) ? null : index
}

export type Sizing = {
  /** The other sides go along in proportion. */
  even: boolean
  /** The middle stays, not the opposite side. */
  fromMiddle: boolean
}

/** Whether a layer is a drawing of several shapes, such as the mark of a logo: a frame that holds nothing else. */
const isDrawing = ({ kind, direction, layers }: Layer): boolean => kind === 'frame' && !direction && layers.length > 1 && layers.every(({ kind: inner }) => inner === 'shape')

/** Whether a layer keeps its proportions when a corner is pulled, unless Shift says otherwise. */
export const keepsProportions = (layer: Layer): boolean => isDrawing(layer) || (layer.kind !== 'shape' && layer.kind !== 'frame')

/** The sides a box gets when `handle` is pulled to `point` of the page. */
function pulled(place: Place, handle: Handle, point: Point, { even, fromMiddle }: Sizing): { width: number; height: number; middle: Point } {
  const [, , , , , , width, height] = place
  const at = within(place, point)
  const side = (where: 0 | 0.5 | 1, value: number, long: number) => {
    if (where === 0.5) return long
    const out = where === 1 ? value : long - value
    return Math.max(1, fromMiddle ? 2 * out - long : out)
  }
  let [wide, high] = [side(handle.x, at.x, width), side(handle.y, at.y, height)]
  if (even && width > 0 && height > 0) {
    const scale = Math.max(handle.x === 0.5 ? 0 : wide / width, handle.y === 0.5 ? 0 : high / height)
    ;[wide, high] = [width * scale, height * scale]
  }
  if (height === 0) high = 0
  const [x, y] = fromMiddle ? [0.5, 0.5] : [1 - handle.x, 1 - handle.y]
  const still = pointOf(place, x * width, y * height)
  // From the point that stays to the new middle, turned as the box is.
  const [dx, dy] = [(0.5 - x) * wide, (0.5 - y) * high]
  const [a, b, c, d] = place
  return { width: wide, height: high, middle: { x: still.x + a * dx + c * dy, y: still.y + b * dx + d * dy } }
}

/** One layer sized by a handle. */
export function sizedTo(one: Taken, handle: Handle, point: Point, sizing: Sizing): Step[] {
  const { layer, place, holder, laidOut } = one
  const isCorner = handle.x !== 0.5 && handle.y !== 0.5
  const { width, height, middle } = pulled(place, handle, point, { ...sizing, even: sizing.even && isCorner })
  const { frame } = boxIn(holder, middle, { width, height }, turnOf(place))
  const spot: Record<string, number> = laidOut ? {} : { x: frame.x, y: frame.y }
  // Letters grow with the corner of a text, and all that is in a group with that of the group.
  if (isCorner && (layer.kind === 'group' || (sizing.even && (layer.kind === 'text' || isDrawing(layer))))) {
    const scaled: Step = { command: 'layer.resize', params: { id: layer.id, width: Math.max(0.01, frame.width) } }
    return laidOut ? [scaled] : [scaled, setBox(layer.id, spot)]
  }
  const sides: Record<string, number> = { ...(handle.x === 0.5 ? {} : { width: frame.width }), ...(handle.y === 0.5 && !(sizing.even && isCorner) ? {} : { height: frame.height }) }
  return [setBox(layer.id, { ...spot, ...sides })]
}

/** Several layers scaled together: the corner opposite to `handle` stays. */
export function allSizedTo(taken: readonly Taken[], handle: Handle, point: Point, fromMiddle: boolean): Step[] {
  const box = around(taken.map(({ place }) => edgesOf(place)))
  if (!box) return []
  const [left, top, right, bottom] = box
  const corner = { x: handle.x === 1 ? right : left, y: handle.y === 1 ? bottom : top }
  const still = fromMiddle ? { x: (left + right) / 2, y: (top + bottom) / 2 } : { x: handle.x === 1 ? left : right, y: handle.y === 1 ? top : bottom }
  const share = (now: number, was: number) => (Math.abs(was) < 0.01 ? 0 : now / was)
  const scale = Math.max(0.01, share(point.x - still.x, corner.x - still.x), share(point.y - still.y, corner.y - still.y))
  return taken.flatMap(({ layer, place, holder }) => {
    const [size, middle] = [{ width: place[6] * scale, height: place[7] * scale }, middleOf(place)]
    const { frame } = boxIn(holder, { x: still.x + (middle.x - still.x) * scale, y: still.y + (middle.y - still.y) * scale }, size, turnOf(place))
    return [
      { command: 'layer.resize', params: { id: layer.id, width: Math.max(0.01, frame.width) } },
      setBox(layer.id, { x: frame.x, y: frame.y }),
    ]
  })
}

/** The middle that layers are turned about. */
export function pivotOf(taken: readonly Taken[]): Point {
  if (taken.length === 1 && taken[0]) return middleOf(taken[0].place)
  const [left, top, right, bottom] = around(taken.map(({ place }) => edgesOf(place))) ?? ([0, 0, 0, 0] as Edges)
  return { x: (left + right) / 2, y: (top + bottom) / 2 }
}

/** Layers turned by `degrees` about `pivot`. */
export function turnedBy(taken: readonly Taken[], pivot: Point, degrees: number): Step[] {
  return taken.map(({ layer, place, holder, laidOut }) => {
    const { frame, rotation } = boxIn(holder, turned(middleOf(place), pivot, degrees), { width: place[6], height: place[7] }, turnOf(place) + degrees)
    return laidOut ? { command: 'layer.set', params: { ids: [layer.id], rotation } } : setBox(layer.id, { x: frame.x, y: frame.y }, { rotation })
  })
}

/** A turn drawn to steps of 15 degrees, or to upright and lying when it is nearly so. */
export function evenTurn(degrees: number, steps: boolean): number {
  if (steps) return Math.round(degrees / 15) * 15
  const right = Math.round(degrees / 90) * 90
  return Math.abs(degrees - right) < 2 ? right : degrees
}

/** The box drawn from one point to another; a square with Shift. */
export function drawnBox(from: Point, to: Point, square: boolean): Edges {
  let [dx, dy] = [to.x - from.x, to.y - from.y]
  if (square) {
    const side = Math.max(Math.abs(dx), Math.abs(dy))
    ;[dx, dy] = [Math.sign(dx || 1) * side, Math.sign(dy || 1) * side]
  }
  return [Math.min(from.x, from.x + dx), Math.min(from.y, from.y + dy), Math.max(from.x, from.x + dx), Math.max(from.y, from.y + dy)]
}
