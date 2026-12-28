/** Edges and middles that a moved box is drawn to: the page's, and those of the layers beside it. */
import type { Edges } from './geometry'

export type Lines = { x: readonly number[]; y: readonly number[] }
/** A line shown while something lies on it: across the page at `at`. */
export type Guide = { axis: 'x' | 'y'; at: number }

/** The left, the middle and the right of each, and their tops, middles and bottoms. */
export function linesOf(boxes: readonly Edges[]): Lines {
  return {
    x: boxes.flatMap(([left, , right]) => [left, (left + right) / 2, right]),
    y: boxes.flatMap(([, top, , bottom]) => [top, (top + bottom) / 2, bottom]),
  }
}

/** How far to go from one of `own` to the nearest of `lines`, when one is no further than `reach`. */
function nearest(own: readonly number[], lines: readonly number[], reach: number): number | null {
  let best: number | null = null
  for (const from of own) {
    for (const to of lines) {
      const by = to - from
      if (Math.abs(by) <= reach && (best === null || Math.abs(by) < Math.abs(best))) best = by
    }
  }
  return best
}

const lying = (axis: 'x' | 'y', own: readonly number[], lines: readonly number[]): Guide[] =>
  [...new Set(lines.filter((line) => own.some((from) => Math.abs(line - from) < 0.01)))].map((at) => ({ axis, at }))

/** `box` moved onto lines that are near, and the lines it lies on then. */
export function snapBox([left, top, right, bottom]: Edges, lines: Lines, reach: number): { by: { x: number; y: number }; guides: Guide[] } {
  const [xs, ys] = [
    [left, (left + right) / 2, right],
    [top, (top + bottom) / 2, bottom],
  ]
  const [x, y] = [nearest(xs, lines.x, reach) ?? 0, nearest(ys, lines.y, reach) ?? 0]
  const guides = [
    ...lying('x', xs.map((at) => at + x), lines.x),
    ...lying('y', ys.map((at) => at + y), lines.y),
  ]
  return { by: { x, y }, guides }
}

/** A point drawn to lines that are near; only along the axes it is free on. */
export function snapPoint(point: { x: number; y: number }, lines: Lines, reach: number, free: { x: boolean; y: boolean }): { point: { x: number; y: number }; guides: Guide[] } {
  const x = free.x ? nearest([point.x], lines.x, reach) : null
  const y = free.y ? nearest([point.y], lines.y, reach) : null
  const snapped = { x: point.x + (x ?? 0), y: point.y + (y ?? 0) }
  return { point: snapped, guides: [...(x === null ? [] : [{ axis: 'x' as const, at: snapped.x }]), ...(y === null ? [] : [{ axis: 'y' as const, at: snapped.y }])] }
}
