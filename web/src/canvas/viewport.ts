/** What part of the table the pages lie on is seen: they lie beside each other, their tops in line. */
import type { Page, Size } from '../design/model'
import type { Edges, Place, Point } from './geometry'

/** The room between two pages. */
const GAP = 96
/** The room around what is fitted, in pixels. */
const AROUND = 48
const [LEAST, MOST] = [0.02, 16]

/** The point of the table at the top left, the pixels a point has, and the size of the view in pixels. */
export type Port = { x: number; y: number; zoom: number; width: number; height: number }
export type Spot = { id: string; x: number; size: Size }

export function spotsOf(pages: readonly Page[]): Spot[] {
  let x = 0
  return pages.map(({ id, size }) => {
    const spot = { id, x, size }
    x += size.width + GAP
    return spot
  })
}

export const limited = (zoom: number): number => Math.min(MOST, Math.max(LEAST, zoom))

/** The view at another zoom, the point under `at` (in pixels) staying where it is. */
export function zoomed(port: Port, zoom: number, at: Point): Port {
  const next = limited(zoom)
  const by = 1 / port.zoom - 1 / next
  return { ...port, zoom: next, x: port.x + at.x * by, y: port.y + at.y * by }
}

/** The view with `area` of the table in its middle, as large as it goes. */
export function fitted(port: Port, [left, top, right, bottom]: Edges): Port {
  const [width, height] = [Math.max(1, right - left), Math.max(1, bottom - top)]
  const zoom = limited(Math.min(4, Math.max(1, port.width - 2 * AROUND) / width, Math.max(1, port.height - 2 * AROUND) / height))
  return { ...port, zoom, x: left + width / 2 - port.width / zoom / 2, y: top + height / 2 - port.height / zoom / 2 }
}

export const areaOf = ({ x, size }: Spot): Edges => [x, 0, x + size.width, size.height]

/** The point of a page under a point of the view, and back. */
export const toPage = (port: Port, spot: Spot, at: Point): Point => ({ x: at.x / port.zoom + port.x - spot.x, y: at.y / port.zoom + port.y })
export const toView = (port: Port, spot: Spot, at: Point): Point => ({ x: (at.x + spot.x - port.x) * port.zoom, y: (at.y - port.y) * port.zoom })

/** A place of the page as it lies in the view. */
export function placed(port: Port, spot: Spot, [a, b, c, d, left, top, width, height]: Place): Place {
  const { x, y } = toView(port, spot, { x: left, y: top })
  return [a, b, c, d, x, y, width * port.zoom, height * port.zoom]
}

/** The page at a point of the view. */
export function spotAt(port: Port, spots: readonly Spot[], at: Point): Spot | null {
  return spots.find((spot) => {
    const { x, y } = toPage(port, spot, at)
    return x >= 0 && y >= 0 && x <= spot.size.width && y <= spot.size.height
  }) ?? null
}
