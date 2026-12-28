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

/** The layer a press at `point` means: one beside what is chosen when that is in a group or a frame, else one of the page's own. */
export function pick(design: Design, view: PageView, page: string, point: Point, zoom: number, selected: readonly string[]): Layer | null {
  let holder = design.layers.get(design.layers.get(selected[0] ?? '')?.parent ?? '')
  while (holder) {
    const found = under(view, [holder], point, zoom) && under(view, holder.layers, point, zoom)
    if (found) return found
    holder = design.layers.get(holder.parent)
  }
  return under(view, pageOf(design, page)?.layers ?? [], point, zoom)
}

/** The layer in `layer` at `point`, one step in. */
export const pickIn = (view: PageView, layer: Layer, point: Point, zoom: number): Layer | null => under(view, layer.layers, point, zoom)

/** The innermost layer at `point`. */
export function pickDeep(design: Design, view: PageView, page: string, point: Point, zoom: number): Layer | null {
  let found = under(view, pageOf(design, page)?.layers ?? [], point, zoom)
  for (let inner = found; inner; inner = under(view, inner.layers, point, zoom)) found = inner
  return found
}

/** The page's own layers that `box` touches. */
export function pickAll(design: Design, view: PageView, page: string, box: Edges): string[] {
  const touched = (layer: Layer) => {
    const place = view.frames[layer.id]
    return place !== undefined && !layer.hidden && !layer.locked && meets(edgesOf(place), box)
  }
  return (pageOf(design, page)?.layers ?? []).filter(touched).map(({ id }) => id)
}
