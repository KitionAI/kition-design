/** The canvas: the pages beside each other as the engine draws them, and what the hand does there. */
import { useCallback, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type PointerEvent, type ReactNode, type RefObject } from 'react'
import { ContextMenu, isMac, type KitCanvasHandle } from '@kition/base/editor'
import { Scrollbar } from '@kition/tessera/ui'
import { sizeName } from '../design/model'
import type { PictureAssets } from '../pictures/assets'
import { typeOf } from '../pictures/pictures'
import { activePage, addFiles, readFiles, replacePicture } from '../view/add'
import { choose } from '../view/view'
import { createStore, useStore, type Store } from '../view/store'
import { useDesign, useView } from '../openDesign'
import { edgesOf, type Edges, type Point } from './geometry'
import { Marks, NOTHING_SHOWN, type Shown } from './Marks'
import { PageArt } from './PageArt'
import { TextEditing, type TextHand } from './TextEditing'
import { useGestures, type Keys } from './useGestures'
import { areaOf, fitted, kept, reachOf, spotsOf, toView, zoomed, type Port, type Spot } from './viewport'

const keysOf = (event: { shiftKey: boolean; altKey: boolean; metaKey: boolean; ctrlKey: boolean }): Keys => ({ shift: event.shiftKey, alt: event.altKey, main: isMac() ? event.metaKey : event.ctrlKey })
const holdsFiles = (data: DataTransfer | null): boolean => [...(data?.types ?? [])].includes('Files')
/** How much of a page has to be in sight for it to stay where it is when it is chosen. */
const ENOUGH = 0.8
/** Whether what has the keyboard writes with it. */
const writes = (target: EventTarget | null): boolean => target instanceof HTMLElement && target.closest('input, textarea, select, [contenteditable="true"]') !== null

/** Safari's own event for two fingers on a trackpad. */
type PinchEvent = UIEvent & { scale: number; clientX: number; clientY: number }

export function Stage({ canvas, assets, onZoom, menu }: { canvas: RefObject<KitCanvasHandle | null>; assets: PictureAssets | null; onZoom: (zoom: number) => void; menu: () => ReactNode }) {
  const openDesign = useDesign()
  const { design, view, t, readOnly } = openDesign
  const latest = useRef(openDesign)
  latest.current = openDesign
  const root = useRef<HTMLDivElement>(null)
  const text = useRef<TextHand | null>(null)
  const spots = useMemo(() => spotsOf(design.pages), [design.pages])
  const spotsNow = useRef(spots)
  spotsNow.current = spots
  const port = useMemo<Store<Port>>(() => createStore<Port>({ x: 0, y: 0, zoom: 1, width: 0, height: 0 }, (value) => kept(value, spotsNow.current)), [])
  const shown = useMemo<Store<Shown>>(() => createStore<Shown>(NOTHING_SHOWN), [])
  const allSpots = useCallback(() => spotsNow.current, [])
  const gestures = useGestures(openDesign, { port, shown, spots: allSpots, text })
  const [spaced, setSpaced] = useState(false)
  const [held, setHeld] = useState(false)
  const [cursor, setCursor] = useState('default')
  const [asked, setAsked] = useState<{ x: number; y: number } | null>(null)

  const now = useStore(port, (value) => value)
  const page = useView((value) => value.page)
  const tool = useView((value) => value.tool)
  const editing = useView((value) => value.editing)
  const active = spots.find(({ id }) => id === page) ?? spots[0]

  const at = (event: { clientX: number; clientY: number }): Point => {
    const box = root.current?.getBoundingClientRect()
    return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) }
  }

  /** The view as the last fitting left it: while it is still so, the page is fitted again when the room changes. */
  const fittedTo = useRef<Port | null>(null)
  const show = useCallback(
    (area: Edges) => {
      port.set((value) => fitted(value, area))
      fittedTo.current = port.get()
    },
    [port],
  )
  const fit = useCallback(() => {
    const spot = spotsNow.current.find(({ id }) => id === view.get().page) ?? spotsNow.current[0]
    if (spot) show(areaOf(spot))
  }, [show, view])

  // The view's size, and the first page fitted once both are known.
  const placedOnce = useRef(false)
  const known = spots.length > 0
  useLayoutEffect(() => {
    const element = root.current
    if (!element) return
    const measure = () => {
      const { width, height } = element.getBoundingClientRect()
      if (!width || !height) return
      const [before, last] = [port.get(), fittedTo.current]
      const stays = last !== null && before.x === last.x && before.y === last.y && before.zoom === last.zoom
      port.set({ width, height })
      if ((!placedOnce.current || (stays && (before.width !== width || before.height !== height))) && spotsNow.current.length) {
        placedOnce.current = true
        fit()
      }
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [fit, known, port])

  // With fewer or smaller pages the view may be beside them.
  useEffect(() => port.set({}), [port, spots])

  // A page that is chosen elsewhere, or is new, comes into view.
  const cameTo = useRef<string | null>(null)
  useEffect(() => {
    const spot = spots.find(({ id }) => id === page)
    const { x, y, zoom, width, height } = port.get()
    if (!spot || !width || !placedOnce.current || cameTo.current === page) return
    cameTo.current = page
    const [left, top, right, bottom] = areaOf(spot)
    const across = Math.min(right, x + width / zoom) - Math.max(left, x)
    const down = Math.min(bottom, y + height / zoom) - Math.max(top, y)
    const seen = across > 0 && down > 0 ? (across * down) / ((right - left) * (bottom - top)) : 0
    // One that was pressed stays under the hand.
    if (seen < (gestures.dragging() ? Number.MIN_VALUE : ENOUGH)) show(areaOf(spot))
  }, [gestures, page, port, show, spots])

  useEffect(() => onZoom(now.zoom), [now.zoom, onZoom])

  useImperativeHandle(canvas, () => {
    const about = (): Point => ({ x: port.get().width / 2, y: port.get().height / 2 })
    return {
      view: () => (port.get().width ? { ...port.get() } : null),
      fit,
      show: ({ x0, y0, x1, y1 }) => port.set((value) => fitted(value, [x0, y0, x1, y1])),
      zoomTo: (zoom) => port.set((value) => zoomed(value, zoom, about())),
      zoomBy: (factor) => port.set((value) => zoomed(value, value.zoom * factor, about())),
      panTo: (x, y) => port.set({ x, y }),
      redraw: () => latest.current.views.again(),
      retryRender: async () => {
        latest.current.views.again()
        return true
      },
    }
  }, [fit, port])

  // Scrolling and zooming; React's own wheel events cannot keep the page from zooming.
  useEffect(() => {
    const element = root.current
    if (!element) return
    const wheel = (event: WheelEvent) => {
      event.preventDefault()
      const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? port.get().height : 1
      const [dx, dy] = [event.deltaX * scale, event.deltaY * scale]
      if (event.ctrlKey || event.metaKey) port.set((value) => zoomed(value, value.zoom * Math.exp(-Math.max(-60, Math.min(60, dy)) * 0.01), at(event)))
      else {
        const sideways = event.shiftKey && !dx
        port.set((value) => ({ x: value.x + (sideways ? dy : dx) / value.zoom, y: value.y + (sideways ? 0 : dy) / value.zoom }))
      }
    }
    let began = 1
    const pinch = (event: Event) => {
      event.preventDefault()
      const { type, scale } = event as PinchEvent
      if (type === 'gesturestart') began = port.get().zoom
      else port.set((value) => zoomed(value, began * scale, at(event as PinchEvent)))
    }
    element.addEventListener('wheel', wheel, { passive: false })
    element.addEventListener('gesturestart', pinch)
    element.addEventListener('gesturechange', pinch)
    return () => {
      element.removeEventListener('wheel', wheel)
      element.removeEventListener('gesturestart', pinch)
      element.removeEventListener('gesturechange', pinch)
    }
  }, [port])

  // Space holds the table while it is down; Escape gives a drag up before anything else hears it.
  useEffect(() => {
    const down = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape' && gestures.cancel()) {
        event.preventDefault()
        event.stopPropagation()
        setHeld(false)
      } else if (event.key === ' ' && !writes(event.target) && root.current && (document.activeElement === document.body || root.current.contains(document.activeElement))) {
        event.preventDefault()
        setSpaced(true)
      }
    }
    const up = (event: globalThis.KeyboardEvent) => event.key === ' ' && setSpaced(false)
    const away = () => setSpaced(false)
    window.addEventListener('keydown', down, true)
    window.addEventListener('keyup', up, true)
    window.addEventListener('blur', away)
    return () => {
      window.removeEventListener('keydown', down, true)
      window.removeEventListener('keyup', up, true)
      window.removeEventListener('blur', away)
    }
  }, [gestures])

  const press = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button > 1) return
    const wasEditing = view.get().editing
    event.currentTarget.setPointerCapture(event.pointerId)
    gestures.press(at(event), keysOf(event), spaced || event.button === 1)
    setHeld(true)
    // The words that are written in keep the keyboard.
    if (!wasEditing || view.get().editing !== wasEditing) event.currentTarget.focus({ preventScroll: true })
  }
  const release = (event: PointerEvent<HTMLDivElement>) => {
    gestures.release(at(event), keysOf(event))
    setHeld(false)
  }

  const panning = spaced || tool === 'hand'
  return (
    <div className="design-table">
      <div
        ref={root}
        className="design-stage"
        data-testid="design-canvas"
        data-zoom={now.zoom}
        data-x={now.x}
        data-y={now.y}
        tabIndex={0}
        role="application"
        aria-label={t('canvas')}
        style={{ cursor: panning ? (held ? 'grabbing' : 'grab') : cursor }}
        onMouseDown={(event) => event.preventDefault()}
        onPointerDown={press}
        onPointerMove={(event) => {
          if (gestures.dragging()) gestures.move(at(event), keysOf(event))
          else setCursor(gestures.hover(at(event), keysOf(event)))
        }}
        onPointerUp={release}
        onPointerCancel={() => {
          gestures.cancel()
          setHeld(false)
        }}
        onPointerLeave={() => shown.set({ hover: null })}
        onDoubleClick={(event) => {
          const under = gestures.under(at(event))
          if (view.get().editing && under) text.current?.word(under.point)
          else gestures.enter(at(event))
        }}
        onContextMenu={(event) => {
          event.preventDefault()
          if (writes(event.target)) return
          const under = gestures.under(at(event))
          if (!under) return
          if (!under.layer) view.set({ page: under.spot.id, selected: [], editing: null })
          else if (!view.get().selected.includes(under.layer.id)) choose(view, design, [under.layer.id])
          setAsked({ x: event.clientX, y: event.clientY })
        }}
        onDragOver={(event) => {
          if (readOnly || !holdsFiles(event.dataTransfer)) return
          event.preventDefault()
          event.dataTransfer.dropEffect = 'copy'
        }}
        onDrop={(event) => {
          if (readOnly || !holdsFiles(event.dataTransfer)) return
          event.preventDefault()
          const [files, under] = [[...event.dataTransfer.files], gestures.under(at(event))]
          if (!under) return
          view.set({ page: under.spot.id })
          void readFiles(files).then((read) => {
            const [file] = read
            // One file let go of over a picture takes its place.
            if (file && read.length === 1 && under.layer?.kind === 'image' && typeOf(file.bytes)) return replacePicture(latest.current, assets, under.layer.id, file)
            return addFiles(latest.current, assets, read, under.point)
          })
        }}
      >
        {spots.map((spot) => {
          const { x, y } = toView(now, spot, { x: 0, y: 0 })
          const [width, height] = [spot.size.width * now.zoom, spot.size.height * now.zoom]
          // One far out of sight is not drawn; its place is kept.
          if (x > now.width || y > now.height || x + width < 0 || y + height < 0) return null
          const { name } = design.pages.find(({ id }) => id === spot.id) ?? { name: '' }
          return (
            <div key={spot.id} className="design-page" data-active={spot.id === active?.id} style={{ transform: `translate(${x}px, ${y}px)` }}>
              <div className="design-page-name" style={{ width }}>
                <span>{name}</span> <span className="design-page-size">{sizeName(spot.size)}</span>
              </div>
              <PageArt page={spot.id} size={spot.size} width={width} height={height} />
            </div>
          )
        })}
        {active && now.width ? (
          <>
            <Marks port={now} spot={active} shown={shown} />
            {editing && design.layers.has(editing) ? <TextEditing key={editing} id={editing} port={port} spot={active} hand={text} /> : null}
          </>
        ) : null}
      </div>
      <Bars port={port} spots={spots} />
      {asked ? (
        <ContextMenu at={asked} onClose={() => setAsked(null)} label={t('canvas')} testId="design-canvas-menu">
          {menu()}
        </ContextMenu>
      ) : null}
    </div>
  )
}

/** The scrollbars, each while a part of the pages is out of sight, and as long as it is held. */
function Bars({ port, spots }: { port: Store<Port>; spots: readonly Spot[] }) {
  const { t } = useDesign()
  const now = useStore(port, (value) => value)
  const reach = reachOf(now, spots)
  const [held, setHeld] = useState<'x' | 'y' | null>(null)
  const [across, down] = [(spots.at(-1)?.x ?? 0) + (spots.at(-1)?.size.width ?? 0), Math.max(0, ...spots.map(({ size }) => size.height))]
  // It is let go wherever the pointer is by then.
  const hold = (axis: 'x' | 'y') => {
    setHeld(axis)
    const over = new AbortController()
    for (const end of ['pointerup', 'pointercancel']) {
      window.addEventListener(end, () => { setHeld(null); over.abort() }, { signal: over.signal })
    }
  }
  const isCut = { x: now.x > 0 || now.x + now.width / now.zoom < across, y: now.y > 0 || now.y + now.height / now.zoom < down }
  const bars = (['x', 'y'] as const).filter((axis) => (held === axis || isCut[axis]) && (reach[axis].most - reach[axis].least) * now.zoom > 1)
  return bars.length && now.width ? (
    <div className="design-scrollbars" data-both={bars.length > 1 || undefined} onPointerDownCapture={({ target }) => hold(target instanceof Element && target.closest('[aria-orientation="horizontal"]') ? 'x' : 'y')}>
      {bars.map((axis) => (
        <Scrollbar
          key={axis}
          label={t(axis === 'x' ? 'canvas.scrollAcross' : 'canvas.scrollDown')}
          orientation={axis === 'x' ? 'horizontal' : 'vertical'}
          value={(now[axis] - reach[axis].least) * now.zoom}
          max={(reach[axis].most - reach[axis].least) * now.zoom}
          page={axis === 'x' ? now.width : now.height}
          onChange={(value) => port.set({ [axis]: reach[axis].least + value / now.zoom })}
        />
      ))}
    </div>
  ) : null
}

/** The part of the table the chosen layers lie in, for the canvas to show. */
export function areaOfChosen(openDesign: ReturnType<typeof useDesign>): { x0: number; y0: number; x1: number; y1: number } | null {
  const page = activePage(openDesign)
  const spot = page && spotsOf(openDesign.design.pages).find(({ id }) => id === page.id)
  const frames = page && openDesign.views.get(page.id)?.frames
  const edges = openDesign.view.get().selected.flatMap((id) => (frames?.[id] ? [edgesOf(frames[id])] : []))
  if (!spot || !edges.length) return null
  return {
    x0: spot.x + Math.min(...edges.map(([left]) => left)),
    y0: Math.min(...edges.map(([, top]) => top)),
    x1: spot.x + Math.max(...edges.map(([, , right]) => right)),
    y1: Math.max(...edges.map(([, , , bottom]) => bottom)),
  }
}
