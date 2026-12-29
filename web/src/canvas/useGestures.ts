/** What the pointer does on the canvas: every press begins one drag, which is told where the pointer goes and ends once. */
import { useMemo, useRef, type RefObject } from 'react'
import { outermost, pageOf, type Layer } from '../design/model'
import { drawNew } from '../view/add'
import { choose } from '../view/view'
import type { Answer, Live } from '../view/live'
import type { Store } from '../view/store'
import { together, type Step, type OpenDesign } from '../openDesign'
import { around, edgesOf, holds, turnOf, upright, within, type Edges, type Place, type Point } from './geometry'
import { allSizedTo, copiedBy, drawnBox, evenTurn, freed, isLine, keepsProportions, movedBy, pivotOf, placeAmong, sizedTo, take, takenOut, turnedBy, waysOf, type Taken } from './gestures'
import { NOTHING_SHOWN, type Shown } from './Marks'
import { cursorOf, gripAt, handleAt, handlesOf, type Handle } from './handles'
import { pick, pickAll, pickDeep, pickIn } from './pick'
import { linesOf, snapBox, snapPoint, type Lines } from './snap'
import type { TextHand } from './TextEditing'
import { placed, spotAt, toPage, type Port, type Spot } from './viewport'

/** How far the pointer goes before a press is a drag, and how near something is drawn to a line, in pixels. */
const [STARTS, REACH] = [3, 6]

export type Keys = { shift: boolean; alt: boolean; main: boolean }
type Drag = { move: (at: Point, keys: Keys) => void; end: (at: Point, keys: Keys, moved: boolean) => void; cancel: () => void }

export type Table = {
  port: Store<Port>
  shown: Store<Shown>
  spots: () => readonly Spot[]
  /** The text that is written in, while one is. */
  text: RefObject<TextHand | null>
}

const degrees = (point: Point, about: Point): number => (Math.atan2(point.y - about.y, point.x - about.x) * 180) / Math.PI
const alike = (one: readonly string[], other: readonly string[]): boolean => one.length === other.length && one.every((id, at) => id === other[at])

export type Gestures = ReturnType<typeof gesturesOn>

function gesturesOn(latest: RefObject<OpenDesign>, { port, shown, spots, text }: Table) {
  let drag: { it: Drag; from: Point; moved: boolean } | null = null
  const spotOf = (id: string | null) => spots().find((spot) => spot.id === id) ?? spots()[0] ?? null
  const active = () => spotOf(latest.current.view.get().page)
  const pageAt = (spot: Spot, at: Point) => toPage(port.get(), spot, at)

  const send = (live: Live, steps: readonly Step[]) => {
    if (!steps.length) return
    const { command, params } = together(steps)
    live.put(command, params)
  }

  /** The lines something on the page may be drawn to: its edges and middles, and those of the layers beside what moves. */
  const linesBeside = (spot: Spot, taken: readonly Taken[]): Lines => {
    const { design, views } = latest.current
    const [frames, moving] = [views.get(spot.id)?.frames ?? {}, new Set(taken.map(({ layer }) => layer.id))]
    const first = taken[0]
    const holder = first ? design.layers.get(first.layer.parent) : undefined
    const beside: readonly Layer[] = holder?.layers ?? pageOf(design, spot.id)?.layers ?? []
    const boxes = beside.filter(({ id, hidden }) => !hidden && !moving.has(id)).flatMap(({ id }) => (frames[id] ? [edgesOf(frames[id])] : []))
    const held = first?.holder ? [edgesOf(first.holder)] : []
    return linesOf([[0, 0, spot.size.width, spot.size.height], ...held, ...boxes])
  }

  const pan = (from: Point): Drag => {
    const { x, y } = port.get()
    const go = (at: Point) => port.set((now) => ({ x: x - (at.x - from.x) / now.zoom, y: y - (at.y - from.y) / now.zoom }))
    return { move: go, end: go, cancel: () => port.set({ x, y }) }
  }

  const marquee = (spot: Spot, start: Point, keys: Keys): Drag => {
    const { view } = latest.current
    const before = keys.shift ? view.get().selected : []
    const end = () => shown.set({ box: null })
    if (!keys.shift) view.set({ selected: [], editing: null })
    return {
      move: (at) => {
        const box = drawnBox(start, pageAt(spot, at), false)
        shown.set({ box })
        const { design, views } = latest.current
        const drawn = views.get(spot.id)
        const ids = drawn ? [...new Set([...before, ...pickAll(design, drawn, spot.id, box)])] : []
        if (!alike(ids, view.get().selected)) view.set({ selected: ids })
      },
      end,
      cancel: () => {
        end()
        view.set({ selected: before })
      },
    }
  }

  const draw = (spot: Spot, start: Point): Drag => {
    const clear = () => shown.set({ box: null, line: null })
    const { tool } = latest.current.view.get()
    const isLineTool = tool === 'shape.line'
    /** A line lies level, upright or slanting by steps of 15 degrees with Shift. */
    const end = (at: Point, keys: Keys): Point => {
      const to = pageAt(spot, at)
      if (!isLineTool || !keys.shift) return to
      const [turn, long] = [(evenTurn(degrees(to, start), true) * Math.PI) / 180, Math.hypot(to.x - start.x, to.y - start.y)]
      return { x: start.x + long * Math.cos(turn), y: start.y + long * Math.sin(turn) }
    }
    return {
      move: (at, keys) => {
        const to = end(at, keys)
        shown.set(isLineTool ? { line: [start, to] } : { box: drawnBox(start, to, keys.shift) })
      },
      end: (at, keys, moved) => {
        clear()
        const page = pageOf(latest.current.design, spot.id)
        const to = end(at, keys)
        if (page) void drawNew(latest.current, tool, page, start, moved ? drawnBox(start, to, keys.shift && !isLineTool) : null, to)
      },
      cancel: clear,
    }
  }

  /** A drag that gives the design one value after another. */
  const holding = (steps: (at: Point, keys: Keys) => readonly Step[], after?: (live: Live) => void): Drag => {
    let live: Live | null = null
    const go = (at: Point, keys: Keys) => {
      const next = steps(at, keys)
      if (next.length) send((live ??= latest.current.live()), next)
    }
    const over = () => shown.set({ guides: [], busy: false })
    return {
      move: (at, keys) => {
        shown.set({ busy: true })
        go(at, keys)
      },
      end: (at, keys, moved) => {
        if (moved) go(at, keys)
        over()
        if (live) after?.(live)
      },
      cancel: () => {
        over()
        void live?.cancel()
      },
    }
  }

  const moving = (spot: Spot, start: Point, held: readonly Taken[]): Drag => {
    const drawn = latest.current.views.get(spot.id)
    const { steps: apart, taken } = drawn ? freed(latest.current.design, drawn, held) : { steps: [], taken: held }
    const lines = linesBeside(spot, taken)
    const box = around(taken.map(({ place }) => edgesOf(place)))
    const one = taken.length === 1 && taken[0]?.laidOut ? taken[0] : null
    const { design, views } = latest.current
    const frames = views.get(spot.id)?.frames ?? {}
    const out = one && drawn ? takenOut(design, drawn, one) : null
    const beside = one ? (design.layers.get(one.layer.parent)?.layers ?? []).flatMap(({ id }) => (frames[id] ? [{ id, place: frames[id] }] : [])) : []
    let [copies, away] = [false, false]
    return holding(
      (at, keys) => {
        const point = pageAt(spot, at)
        copies = keys.alt
        // In its row it changes the order; beside the row it is let go of it.
        const isOut = out !== null && one?.holder != null && !holds(one.holder, point)
        if (one && !copies && !isOut) {
          const index = placeAmong(one, beside, point)
          // Back where it was is a value too, once it has been elsewhere.
          if (index === null && !away) return []
          away = true
          return [{ command: 'layer.move', params: { ids: [one.layer.id], index: index ?? beside.findIndex(({ id }) => id === one.layer.id) } }]
        }
        let by = { x: point.x - start.x, y: point.y - start.y }
        if (keys.shift) by = Math.abs(by.x) > Math.abs(by.y) ? { x: by.x, y: 0 } : { x: 0, y: by.y }
        if (box && !keys.main) {
          const snapped = snapBox([box[0] + by.x, box[1] + by.y, box[2] + by.x, box[3] + by.y], lines, REACH / port.get().zoom)
          by = { x: by.x + (keys.shift && by.x === 0 ? 0 : snapped.by.x), y: by.y + (keys.shift && by.y === 0 ? 0 : snapped.by.y) }
          shown.set({ guides: snapped.guides })
        } else shown.set({ guides: [] })
        away = true
        if (isOut && !copies) return [...out.steps, ...movedBy([out.taken], by)]
        const steps = copies ? [copiedBy(taken, by)] : movedBy(taken, by)
        return steps.length ? [...apart, ...steps] : []
      },
      (live) => {
        if (!copies) return
        void live.done().then((answer) => {
          const { view, design: now } = latest.current
          const { ids } = ([answer?.results ?? answer].flat().at(-1) ?? {}) as Answer
          if (Array.isArray(ids)) choose(view, now, ids as string[])
        })
      },
    )
  }

  const sizing = (spot: Spot, start: Point, taken: readonly Taken[], place: Place, handle: Handle): Drag => {
    const lines = linesBeside(spot, taken)
    const corner = handleAt(place, handle)
    const off = { x: corner.x - start.x, y: corner.y - start.y }
    const [one] = taken
    const upwards = Math.abs(turnOf(place)) < 0.01
    return holding((at, keys) => {
      const point = pageAt(spot, at)
      let to = { x: point.x + off.x, y: point.y + off.y }
      if (upwards && !keys.main) {
        const snapped = snapPoint(to, lines, REACH / port.get().zoom, { x: handle.x !== 0.5, y: handle.y !== 0.5 && !(one && isLine(one.layer)) })
        to = snapped.point
        shown.set({ guides: snapped.guides })
      } else shown.set({ guides: [] })
      if (taken.length > 1) return allSizedTo(taken, handle, to, keys.alt)
      return one ? sizedTo(one, handle, to, { even: keepsProportions(one.layer) !== keys.shift, fromMiddle: keys.alt }) : []
    })
  }

  const turning = (spot: Spot, start: Point, taken: readonly Taken[]): Drag => {
    const pivot = pivotOf(taken)
    const [first, was] = [degrees(start, pivot), taken.length === 1 && taken[0] ? turnOf(taken[0].place) : 0]
    return holding((at, keys) => {
      const by = degrees(pageAt(spot, at), pivot) - first
      return turnedBy(taken, pivot, evenTurn(was + by, keys.shift) - was)
    })
  }

  const writing = (hand: TextHand, spot: Spot): Drag => {
    const go = (at: Point) => hand.reach(pageAt(spot, at))
    return { move: go, end: () => undefined, cancel: () => undefined }
  }

  /** The box around what is chosen, on the page, and the handles it has at this zoom. */
  const grips = (spot: Spot) => {
    const { design, views, view, readOnly } = latest.current
    const { selected, editing } = view.get()
    const drawn = views.get(spot.id)
    if (!drawn || readOnly || editing) return null
    const taken = take(design, drawn, selected)
    if (!taken.length || taken.some(({ layer }) => layer.locked)) return null
    const all: Edges | null = around(taken.map(({ place }) => edgesOf(place)))
    const place = taken.length === 1 && taken[0] ? taken[0].place : all && upright(all)
    if (!place) return null
    const seen = placed(port.get(), spot, place)
    return { taken, place, seen, handles: handlesOf(seen, waysOf(taken)) }
  }

  const begin = (at: Point, keys: Keys, pans: boolean): Drag | null => {
    const openDesign = latest.current
    const { view, design, views, readOnly } = openDesign
    if (pans || view.get().tool === 'hand') return pan(at)
    const [on, now] = [spotAt(port.get(), spots(), at), active()]
    // A handle may lie outside its page, over another one.
    const grip = now && view.get().tool === 'select' ? grips(now) : null
    const held = grip && now ? gripAt(grip.seen, grip.handles, true, at) : null
    if (now && grip && held) {
      const start = pageAt(now, at)
      return held.kind === 'turn' ? turning(now, start, grip.taken) : sizing(now, start, grip.taken, grip.place, held.handle)
    }
    const spot = on ?? now
    if (!spot) return null
    const start = pageAt(spot, at)
    if (view.get().tool !== 'select') {
      view.set({ page: spot.id, selected: [], editing: null })
      return readOnly ? null : draw(spot, start)
    }
    const drawn = views.get(spot.id)
    const { editing } = view.get()
    if (editing) {
      const place = drawn?.frames[editing]
      if (text.current && place && spot.id === now?.id && holds(place, start)) {
        text.current.press(start, keys.shift)
        return writing(text.current, spot)
      }
      view.set({ editing: null })
    }
    if (spot.id !== view.get().page) view.set({ page: spot.id, selected: [] })
    const chosen = view.get().selected
    const found = drawn && (keys.main ? pickDeep(design, drawn, spot.id, start, port.get().zoom) : pick(design, drawn, spot.id, start, port.get().zoom, chosen))
    // A press on what is chosen, however deep it lies, holds it.
    const inChosen = drawn && !keys.main && !keys.shift ? outermost(design, chosen).find(({ id, locked }) => !locked && drawn.frames[id] && holds(drawn.frames[id], start)) : undefined
    // So does one on a column that was chosen by its name.
    const layer = inChosen && !(found && chosen.includes(found.id)) && (chosen.length > 1 || (drawn?.plain.has(inChosen.id) && found)) ? inChosen : found
    if (!drawn || !layer) return marquee(spot, start, keys)
    const was = chosen.includes(layer.id)
    if (!was) choose(view, design, keys.shift ? [...chosen, layer.id] : [layer.id])
    const taken = take(design, drawn, view.get().selected).filter((one) => !one.layer.locked)
    const move = readOnly ? null : moving(spot, start, taken)
    return {
      move: (to, held) => move?.move(to, held),
      cancel: () => move?.cancel(),
      end: (to, held, moved) => {
        move?.end(to, held, moved)
        if (moved || !was) return
        // A press on one of several that did not become a drag means that one.
        if (keys.shift) view.set({ selected: chosen.filter((id) => id !== layer.id) })
        else if (found && drawn.plain.has(layer.id)) choose(view, latest.current.design, [found.id])
        else if (chosen.length > 1) choose(view, latest.current.design, [layer.id])
      },
    }
  }

  return {
    press: (at: Point, keys: Keys, pans: boolean) => {
      drag?.it.cancel()
      shown.set({ hover: null })
      const it = begin(at, keys, pans)
      drag = it && { it, from: at, moved: false }
    },
    move: (at: Point, keys: Keys) => {
      if (!drag) return
      drag.moved ||= Math.hypot(at.x - drag.from.x, at.y - drag.from.y) >= STARTS
      if (drag.moved) drag.it.move(at, keys)
    },
    release: (at: Point, keys: Keys) => {
      const ended = drag
      drag = null
      ended?.it.end(at, keys, ended.moved)
    },
    /** Gives the drag up. Whether there was one. */
    cancel: () => {
      const ended = drag
      drag = null
      ended?.it.cancel()
      if (ended) shown.set({ ...NOTHING_SHOWN })
      return ended !== null
    },
    dragging: () => drag !== null,
    /** What lies under the pointer while nothing is held: the outline shown there, and the cursor. */
    hover: (at: Point, keys: Keys): string => {
      const { view, design, views } = latest.current
      const { tool, editing, selected } = view.get()
      const [on, now] = [spotAt(port.get(), spots(), at), active()]
      if (tool === 'hand') return 'grab'
      if (tool !== 'select') return tool === 'text' ? 'text' : 'crosshair'
      const grip = now ? grips(now) : null
      const held = grip ? gripAt(grip.seen, grip.handles, true, at) : null
      if (grip && held) {
        shown.set({ hover: null })
        return held.kind === 'turn' ? 'grab' : cursorOf(grip.seen, held.handle)
      }
      const drawn = on && views.get(on.id)
      if (!on || !drawn) {
        shown.set({ hover: null })
        return 'default'
      }
      const point = pageAt(on, at)
      const place = editing ? drawn.frames[editing] : undefined
      if (place && holds(place, point)) return 'text'
      const found = keys.main ? pickDeep(design, drawn, on.id, point, port.get().zoom) : pick(design, drawn, on.id, point, port.get().zoom, selected)
      shown.set({ hover: on.id === now?.id ? (found?.id ?? null) : null })
      return found ? 'move' : 'default'
    },
    /** Goes into what was pressed twice: a layer of a group or a frame, or the words of a text. */
    enter: (at: Point) => {
      const { view, design, views, readOnly } = latest.current
      const spot = active()
      const drawn = spot && views.get(spot.id)
      const layer = design.layers.get(view.get().selected[0] ?? '')
      if (!spot || !drawn || !layer || view.get().editing || view.get().tool !== 'select') return
      if (layer.kind === 'text') {
        if (!readOnly && !layer.locked) view.set({ editing: layer.id, selected: [layer.id], range: [0, Number.MAX_SAFE_INTEGER] })
        return
      }
      const inner = pickIn(drawn, layer, pageAt(spot, at), port.get().zoom)
      if (inner) choose(view, design, [inner.id])
    },
    /** The layer a menu or a dropped file is for, and where on its page. */
    under: (at: Point): { spot: Spot; point: Point; layer: Layer | null } | null => {
      const { view, design, views } = latest.current
      const spot = spotAt(port.get(), spots(), at) ?? active()
      if (!spot) return null
      const [point, drawn] = [pageAt(spot, at), views.get(spot.id)]
      return { spot, point, layer: drawn ? pick(design, drawn, spot.id, point, port.get().zoom, view.get().selected) : null }
    },
    /** Where a point of the page lies in the box of a layer. */
    inside: (id: string, point: Point): Point | null => {
      const spot = active()
      const place = spot && latest.current.views.get(spot.id)?.frames[id]
      return place ? within(place, point) : null
    },
  }
}

export function useGestures(openDesign: OpenDesign, table: Table): Gestures {
  const latest = useRef(openDesign)
  latest.current = openDesign
  const { port, shown, spots, text } = table
  return useMemo(() => gesturesOn(latest, { port, shown, spots, text }), [port, shown, spots, text])
}
