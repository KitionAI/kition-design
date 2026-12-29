/** What lies over the pages and is no part of them: outlines, handles, guides and the box that is drawn. */
import { useMemo } from 'react'
import { outermost } from '../design/model'
import { usePageView } from '../design/pages'
import { useStore, type Store } from '../view/store'
import { useView, useDesign } from '../openDesign'
import { around, cornersOf, edgesOf, upright, type Edges, type Place, type Point } from './geometry'
import { take, waysOf } from './gestures'
import { handleAt, handlesOf, turnerAt } from './handles'
import type { Guide } from './snap'
import { placed, toView, type Port, type Spot } from './viewport'

/** What a drag shows, in points of the page that is worked on. */
export type Shown = {
  hover: string | null
  guides: readonly Guide[]
  /** The box that chooses, or the one something new will have. */
  box: Edges | null
  line: readonly [Point, Point] | null
  /** Layers are under the hand: their handles are not shown. */
  busy: boolean
}
export const NOTHING_SHOWN: Shown = { hover: null, guides: [], box: null, line: null, busy: false }

const outline = (place: Place): string => cornersOf(place).map(({ x, y }) => `${x},${y}`).join(' ')

export function Marks({ port, spot, shown }: { port: Port; spot: Spot; shown: Store<Shown> }) {
  const { design, views, readOnly } = useDesign()
  const view = usePageView(views, spot.id)
  const selected = useView((now) => now.selected)
  const editing = useView((now) => now.editing)
  const { hover, guides, box, line, busy } = useStore(shown, (now) => now)
  const taken = useMemo(() => (view ? take(design, view, selected) : []), [design, selected, view])
  const chosen = useMemo(() => new Set(outermost(design, selected).map(({ id }) => id)), [design, selected])
  const at = (place: Place) => placed(port, spot, place)
  const hovered = hover && !chosen.has(hover) && !busy ? view?.frames[hover] : undefined

  const free = taken.filter(({ layer }) => !layer.locked)
  const first = taken[0]
  const all = around(taken.map(({ place }) => edgesOf(place)))
  const whole = taken.length === 1 && first ? at(first.place) : all ? at(upright(all)) : null
  const handles = whole && !readOnly && !editing && !busy && free.length === taken.length ? handlesOf(whole, waysOf(taken)) : []
  const corner = box && placed(port, spot, upright(box))
  return (
    <svg className="design-marks" width={port.width} height={port.height} aria-hidden data-testid="design-marks">
      {hovered ? <polygon className="design-hover" points={outline(at(hovered))} /> : null}
      {taken.map(({ layer, place }) => (
        <polygon key={layer.id} className={layer.locked ? 'design-chosen design-chosen-locked' : 'design-chosen'} data-chosen={layer.id} points={outline(at(place))} />
      ))}
      {whole && taken.length > 1 ? <polygon className="design-chosen" points={outline(whole)} /> : null}
      {guides.map(({ axis, at: where }) => {
        const [from, to] = axis === 'x' ? [{ x: where, y: 0 }, { x: where, y: spot.size.height }] : [{ x: 0, y: where }, { x: spot.size.width, y: where }]
        const [one, other] = [toView(port, spot, from), toView(port, spot, to)]
        return <line key={`${axis}${where}`} className="design-guide" data-guide={axis} x1={one.x} y1={one.y} x2={other.x} y2={other.y} />
      })}
      {whole && handles.length ? (
        <>
          <line className="design-chosen" x1={handleAt(whole, { x: 0.5, y: 0 }).x} y1={handleAt(whole, { x: 0.5, y: 0 }).y} x2={turnerAt(whole).x} y2={turnerAt(whole).y} />
          <circle className="design-handle" data-handle="turn" cx={turnerAt(whole).x} cy={turnerAt(whole).y} r={5} />
          {handles.map((handle) => {
            const { x, y } = handleAt(whole, handle)
            return <rect key={`${handle.x} ${handle.y}`} className="design-handle" data-handle={`${handle.x},${handle.y}`} x={x - 4} y={y - 4} width={8} height={8} rx={1.5} />
          })}
        </>
      ) : null}
      {corner ? <rect className="design-box" x={corner[4]} y={corner[5]} width={corner[6]} height={corner[7]} /> : null}
      {line ? <line className="design-chosen" x1={toView(port, spot, line[0]).x} y1={toView(port, spot, line[0]).y} x2={toView(port, spot, line[1]).x} y2={toView(port, spot, line[1]).y} /> : null}
    </svg>
  )
}
