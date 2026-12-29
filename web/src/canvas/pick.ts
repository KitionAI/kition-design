/** Which layer is under the pointer. */
import { pageOf, type Design, type Layer } from '../design/model'
import type { PageView } from '../design/pages'
import { edgesOf, meets, within, type Edges, type Point } from './geometry'

/** A line has no height, and is still to be hit: this far beside it, in pixels. */
const BESIDE = 5

function under(view: PageView, layers: readonly Layer[], point: Point, zoom: number): Layer | null {
  for (const layer of [...layers].reverse()) {
    const place = view.frames[layer.id]
    if (!place || layer.hidden || layer.locked) continue
    const { x, y } = within(place, point)
    const [wide, high] = [Math.max(0, BESIDE / zoom - place[6] / 2), Math.max(0, BESIDE / zoom - place[7] / 2)]
    if (x >= -wide && y >= -high && x <= place[6] + wide && y <= place[7] + high) return layer
  }
  return null
}

/**
 * The layer a hand means among `layers`. A row or a column only says where its layers lie: the one in it is meant,
 * and beside those it is meant itself only where it is seen.
 */
function meant(view: PageView, layers: readonly Layer[], point: Point, zoom: number): Layer | null {
  for (const layer of [...layers].reverse()) {
    if (!under(view, [layer], point, zoom)) continue
    const inner = layer.direction ? meant(view, layer.layers, point, zoom) : null
    if (inner) return inner
    if (!view.plain.has(layer.id)) return layer
  }
  return null
}

/** The layer a press at `point` means: one beside what is chosen when that is in a group or a frame, else one of the page's own. */
export function pick(design: Design, view: PageView, page: string, point: Point, zoom: number, selected: readonly string[]): Layer | null {
  let holder = design.layers.get(design.layers.get(selected[0] ?? '')?.parent ?? '')
  while (holder) {
    const found = under(view, [holder], point, zoom) && meant(view, holder.layers, point, zoom)
    if (found) return found
    holder = design.layers.get(holder.parent)
  }
  return meant(view, pageOf(design, page)?.layers ?? [], point, zoom)
}

/** The layer in `layer` at `point`, one step in. */
export const pickIn = (view: PageView, layer: Layer, point: Point, zoom: number): Layer | null => under(view, layer.layers, point, zoom)

/** The innermost layer at `point`. */
export function pickDeep(design: Design, view: PageView, page: string, point: Point, zoom: number): Layer | null {
  let found = under(view, pageOf(design, page)?.layers ?? [], point, zoom)
  for (let inner = found; inner; inner = under(view, inner.layers, point, zoom)) found = inner
  return found
}

/** The page's own layers that `box` touches, and those in its rows and columns that are not seen themselves. */
export function pickAll(design: Design, view: PageView, page: string, box: Edges): string[] {
  const touched = (layer: Layer) => {
    const place = view.frames[layer.id]
    return place !== undefined && !layer.hidden && !layer.locked && meets(edgesOf(place), box)
  }
  const all = (layers: readonly Layer[]): string[] => layers.filter(touched).flatMap((layer) => (view.plain.has(layer.id) ? all(layer.layers) : [layer.id]))
  return all(pageOf(design, page)?.layers ?? [])
}
