/**
 * Comments on the canvas (KitCommon 1.0, CM-C8, CM-C9): the threads are the editor frame's
 * (`useFrameComments`: `comment.list`, the author the host gives); the kit places their markers and
 * the thread beside the marker. Pins and clusters come from `query('commentPins')` (where each pin
 * sits at this zoom, and which crowd together), drawn as Tessera's `CommentMarker` (a pin, or a
 * pin with the count for a cluster); the open thread is Tessera's `CommentThread` in a popover by
 * its pin; a new comment at a point is Tessera's `CommentComposer` there. Pins show with the
 * Comment tool, the comments panel or View ▸ Comments (on by default), or while a thread or draft
 * is open; a resolved thread's pin shows only while its thread is open (selected in the panel).
 * While the panel's field for a new thread is open its place is marked (the layer outlined, a pin
 * where the thread's will be), and New Comment with nothing selected asks for a press on the
 * canvas (`place.ts`). A click
 * opens a thread, dragging a pin moves it, a cluster zooms in; the Comment tool's press asks for a
 * draft (the `comment.add` request). The frame supplies mentions, reactions and unread marks with the host's people.
 */
import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react'
import { createPortal } from 'react-dom'
import { useFrameComments, type CommentAnchor } from '@kition/sdk/editor'
import { XIcon } from '@kition/tessera/icons/react'
import { CommentComposer, CommentMarker, CommentThread, IconButton, toast, AnchoredPanel } from '@kition/tessera/ui'
import { useDesignKit, useQuery, useView } from '../kit/hooks'
import { useUiRequest } from '../kit/requests'
import { KeyboardReturn } from '../kit/focus'
import { useProtoState } from '../prototype/store'
import './comments.css'
import { onSurface, usePressLayer } from '../canvas/input/order'
import { answerPlace, usePlaceAsked } from './place'

export type Pin = { id: number; author: string; initials: string; color: string; resolved: boolean; unread: boolean; mine: boolean; open: boolean; x: number; y: number }
type Pins = { visible: boolean; pins: Pin[]; clusters: Array<{ ids: number[]; x: number; y: number }>; pinSize: number }

// The open thread or draft (page coordinates), shared with the UI requests. `posted`: the open
// thread is the one the person just posted, whose reply field does not take the keyboard (the next
// key is the canvas's: V, R or Escape leave the Comment tool).
type State = { open: number | null; draft: { x: number; y: number; anchor?: number | boolean } | null; posted?: boolean }
let state: State = { open: null, draft: null }
const listeners = new Set<() => void>()
function setState(next: Partial<State>) {
  state = { ...state, ...next }
  listeners.forEach((listener) => listener())
}
function useCommentState() {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => state,
  )
}

/** The open thread's id, or null. */
export function useOpenComment() {
  return useCommentState().open
}

/** Opens thread `id` (`null` closes it). */
export function openThread(id: number | null) {
  setState({ open: id, draft: null, posted: false })
}

/** The size of a pin (Tessera's `CommentMarker`): its bottom-left corner is the spot. */
const PIN = 24
const POPOVER_W = 300

/** The canvas surface's box in the page, and how a document pixel maps onto it. */
function useSurface() {
  const view = useView()
  const [rect, setRect] = useState<DOMRect | null>(null)
  useLayoutEffect(() => {
    const surface = document.querySelector('[data-testid="kit-canvas-surface"]')
    if (!surface) return undefined
    const update = () => setRect(surface.getBoundingClientRect())
    update()
    const observer = new ResizeObserver(update)
    observer.observe(surface)
    window.addEventListener('resize', update)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', update)
    }
  }, [view?.width, view?.height])
  return { view, rect }
}

/**
 * The thread or draft popover: width 300 at the spot + (36, −28), flipped left when it would leave
 * the canvas; Tessera's `AnchoredPanel` at that corner (a rectangle anchor), on the layer stack.
 * Escape closes it (an edit takes it first); a press on the canvas closes it through the canvas's
 * press order (`usePressLayer`), a press elsewhere does not. Its presses are its own: they do not
 * reach the canvas under it.
 */
function Popover({ spot, rect, children, testId, onClose, focusField = false }: { spot: { x: number; y: number }; rect: DOMRect; children: React.ReactNode; testId: string; onClose: () => void; /** Its field takes the keyboard as it shows. */ focusField?: boolean }) {
  let left = spot.x + 36
  if (left + POPOVER_W > rect.right) left = spot.x - 308
  const top = Math.max(rect.top + 8, Math.min(spot.y - 28, rect.bottom - 200))
  const corner = useMemo(() => ({ left, top, right: left, bottom: top }), [left, top])
  return (
    <span className="design-panel-presses" onPointerDown={(event) => event.stopPropagation()}>
      <AnchoredPanel open anchor={corner} offset={0} flip={false} closeOnPressOutside={false} onClose={onClose} initialFocus={focusField ? 'textarea' : undefined} ownKeys width={POPOVER_W} className="design-comment-popover" testId={testId}>
        <KeyboardReturn />
        {children}
      </AnchoredPanel>
    </span>
  )
}

/** The popover's header: the place's name and Close. */
function Head({ title, onClose }: { title: string; onClose: () => void }) {
  const { t } = useDesignKit()
  return (
    <div className="design-comment-head">
      <span>{title}</span>
      <IconButton size="2xs" icon={XIcon} label={t('Close')} data-tip={t('Close')} onClick={onClose} data-testid="design-comment-close" tooltip="none" />
    </div>
  )
}

/** A shared marker and its anchored thread, for both the design canvas and the presenter. */
export function ThreadMarker({ id, open, initial, unread, testId }: { id: number; open: boolean; initial?: string; unread?: boolean; testId?: string }) {
  const comments = useFrameComments()
  const { t } = useDesignKit()
  const marker = comments?.markerProps(String(id))
  if (!marker || !comments) return null
  const thread = comments.threadProps(String(id))
  return (
    <CommentMarker
      {...marker}
      initial={initial}
      unread={unread && Boolean(comments.panelProps.people?.length)}
      selected={open}
      threadOpen={open}
      testId={testId ?? marker.testId}
      onThreadOpenChange={(show) => {
        if (show) openThread(id)
        else if (state.open === id) {
          openThread(null)
          comments.select(null)
        }
      }}
      renderThread={(close) => thread && (
        <div data-testid="design-comment-thread" onPointerDown={(event) => event.stopPropagation()}>
          <KeyboardReturn />
          <Head title={thread.thread.anchor.label ?? t('Comment')} onClose={close} />
          <CommentThread {...thread} autoFocus onClose={close} testId="design-comment" />
        </div>
      )}
    />
  )
}

export function CommentsLayer() {
  const designKit = useDesignKit()
  const comments = useFrameComments()
  const { t, run, inspect, refresh, editor } = designKit
  const { open, draft, posted } = useCommentState()
  const { view, rect } = useSurface()
  const me = comments?.me ?? null
  const canComment = !designKit.readOnly || editor.host.init.document.comments?.canComment === true
  const zoom = view ? Math.round(view.zoom * 1000) / 1000 : 1
  // Resolved threads have no pin, except the open one (a thread selected in the panel opens): rule
  // H5 of the comments by hand.
  const pins = useQuery<Pins>('commentPins', { zoom, filter: 'open', ...(open !== null ? { open } : {}), ...(me ? { me } : {}) })
  const presenting = useProtoState((p) => p.player?.mode === 'present')
  const drag = useRef<{ id: number; x: number; y: number; moved: boolean } | null>(null)
  const [dragAt, setDragAt] = useState<{ id: number; dx: number; dy: number } | null>(null)

  // The Comment tool shows the comments panel while it is on (as the kit's own panel did); a panel
  // the person opened stays.
  const commentTool = inspect.tool === 'comment'
  const showPanel = comments?.setShown
  const panelShown = comments?.shown === true
  const openedByTool = useRef(false)
  useEffect(() => {
    if (commentTool && !panelShown && !openedByTool.current) {
      openedByTool.current = true
      showPanel?.(true)
    } else if (!commentTool && openedByTool.current) {
      openedByTool.current = false
      if (panelShown) showPanel?.(false)
    }
  }, [commentTool, panelShown, showPanel])

  // A thread chosen in the frame's panel (or by Previous and Next) opens here, its pin centred.
  const chosen = comments?.selected ?? null
  const centre = useRef<(id: number) => void>(() => undefined)
  const pendingCentre = useRef<number | null>(null)
  const chosenPage = comments?.threads.find(thread => thread.id === chosen)?.anchor.page
  useEffect(() => {
    const id = chosen === null ? null : Number(chosen)
    pendingCentre.current = null
    if (id === null || !Number.isFinite(id) || state.open === id) return
    if (canComment) {
      centre.current(id)
    } else {
      pendingCentre.current = id
      if (chosenPage != null && Number(chosenPage) !== inspect.page) void run('page.select', { id: Number(chosenPage) })
    }
    openThread(id)
  }, [chosen])

  // A different page's pins arrive after its selection and viewport have changed.
  useEffect(() => {
    const id = pendingCentre.current
    if (id === null || !pins?.pins.some(pin => pin.id === id)) return
    pendingCentre.current = null
    centre.current(id)
  }, [pins])

  // The engine asks: open a thread (a link, `comment.goto`), or start a draft (the Comment tool's
  // press at a point).
  useUiRequest('comment.goto', (data) => {
    const id = (data as { id?: unknown })?.id
    if (typeof id === 'number') openThread(id)
  })
  useUiRequest('comment.add', (data) => {
    if (!canComment) return
    const at = data as { x?: number; y?: number; anchor?: number | boolean }
    const anchor = typeof at?.anchor === 'number' || typeof at?.anchor === 'boolean' ? at.anchor : undefined
    if (typeof at?.x === 'number' && typeof at.y === 'number') {
      setState({ draft: { x: at.x, y: at.y, ...(anchor === undefined ? {} : { anchor }) }, open: null })
      return
    }
    const bounds = designKit.inspect.selectionArea
    const first = designKit.inspect.selection[0]
    if (!bounds || first === undefined) {
      toast.info(t('Select a layer to comment on, or click with the Comment tool'))
      return
    }
    const area = designKit.inspect.area
    setState({ draft: { x: area.x + bounds.x + bounds.width, y: area.y + bounds.y, anchor: anchor ?? first }, open: null })
  })

  // Presses at the comments' place in the canvas's order (canvas/input/order.ts): the pins, the
  // clusters and the open thread have their own; a press elsewhere on the canvas closes the open
  // thread or draft and goes on (the Comment tool then asks for a draft).
  usePressLayer('comments', (event) => {
    if (event.target instanceof Element && event.target.closest('.design-comment-layer, .design-comment-popover')) return 'own'
    if ((open !== null || draft !== null) && onSurface(event.target)) setState({ open: null, draft: null })
    return undefined
  })

  // Opening an unread thread reads it (the person's read state).
  const unread = open !== null && pins?.pins.some((pin) => pin.id === open && pin.unread)
  useEffect(() => {
    if (canComment && unread && open !== null) void run('comment.markRead', { id: open, ...(me ? { author: me } : {}) })
  }, [canComment, me, open, run, unread])

  // The place of a new thread while its field in the panel is open (H4): its layer outlined and a
  // pin where the thread's pin will be (the layer's top right corner), or a pin at its point.
  const newThread = (comments?.panelProps.newThread ?? null) as CommentAnchor | null
  const pendingLayer = newThread?.ids?.length ? Number(newThread.ids[0]) : null
  const pendingNode = useQuery<{ area?: { x: number; y: number; width: number; height: number } }>('node', { id: pendingLayer ?? 0 }, { skip: pendingLayer === null || !Number.isFinite(pendingLayer) })
  const pendingBox = pendingLayer !== null ? pendingNode?.area ?? null : null
  const pendingSpot = pendingBox ? { x: pendingBox.x + pendingBox.width, y: pendingBox.y } : newThread?.point && !newThread.ids?.length ? newThread.point : null

  // New Comment with nothing selected asks for a place (H2): the next press on the canvas answers
  // it; Escape, or the panel's field closing, cancels it.
  const placing = usePlaceAsked()
  const composing = newThread !== null
  useEffect(() => {
    if (!placing) return undefined
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') answerPlace(null)
    }
    window.addEventListener('keydown', escape, true)
    return () => window.removeEventListener('keydown', escape, true)
  }, [placing])
  const wasComposing = useRef(composing)
  useEffect(() => {
    if (wasComposing.current && !composing) answerPlace(null)
    wasComposing.current = composing
  }, [composing])

  centre.current = (id: number) => {
    const pin = pins?.pins.find((one) => one.id === id)
    const handle = designKit.canvas.current
    const now = handle?.view()
    if (pin && handle && now) handle.panTo(pin.x - now.width / now.zoom / 2, pin.y - now.height / now.zoom / 2)
  }

  if (!view || !rect || !pins) return null
  const shown = pins.visible || commentTool || comments?.shown === true || open !== null || draft !== null || pendingSpot !== null
  const area = inspect.area
  const toScreen = (x: number, y: number) => ({ x: rect.left + (x - view.x) * view.zoom, y: rect.top + (y - view.y) * view.zoom })

  const clustered = new Set(pins.clusters.flatMap((c) => c.ids))
  const justPosted = posted && !presenting ? pins.pins.find((pin) => pin.id === open) : undefined
  const postedThread = justPosted && comments?.threadProps(String(justPosted.id))
  const spotOf = (pin: Pin) => {
    const at = toScreen(pin.x, pin.y)
    return dragAt?.id === pin.id ? { x: at.x + dragAt.dx, y: at.y + dragAt.dy } : at
  }

  const pinDown = (pin: Pin) => (event: React.PointerEvent<HTMLSpanElement>) => {
    if (event.button !== 0) return
    event.stopPropagation()
    event.preventDefault()
    const target = event.currentTarget
    target.setPointerCapture(event.pointerId)
    drag.current = { id: pin.id, x: event.clientX, y: event.clientY, moved: false }
    const move = (e: PointerEvent) => {
      const now = drag.current
      if (!canComment || !now || !pin.mine) return
      const dx = e.clientX - now.x
      const dy = e.clientY - now.y
      if (!now.moved && Math.hypot(dx, dy) < 3) return
      now.moved = true
      setDragAt({ id: pin.id, dx, dy })
    }
    const stop = () => {
      target.removeEventListener('pointermove', move)
      target.removeEventListener('pointerup', up)
      target.removeEventListener('pointercancel', cancel)
      target.removeEventListener('lostpointercapture', cancel)
    }
    // A press the browser cancels, or a capture lost without a release, moves nothing and opens nothing.
    const cancel = () => {
      stop()
      drag.current = null
      setDragAt(null)
    }
    const up = (e: PointerEvent) => {
      stop()
      const now = drag.current
      drag.current = null
      setDragAt(null)
      if (now?.moved) {
        // To the page point it was dropped at, on the frame under it (KitCommon CM-C3 anchor).
        const x = pin.x + (e.clientX - now.x) / view.zoom + area.x
        const y = pin.y + (e.clientY - now.y) / view.zoom + area.y
        void run('comment.move', { id: pin.id, anchor: { page: String(inspect.page), point: { x, y } } }).then(() => refresh())
      } else {
        const next = open === pin.id ? null : pin.id
        openThread(next)
        comments?.select(next === null ? null : String(next))
      }
    }
    target.addEventListener('pointermove', move)
    target.addEventListener('pointerup', up)
    target.addEventListener('pointercancel', cancel)
    target.addEventListener('lostpointercapture', cancel)
  }

  const zoomTo = (ids: number[]) => {
    const handle = designKit.canvas.current
    const chosenPins = pins.pins.filter((pin) => ids.includes(pin.id))
    if (!handle || !chosenPins.length) return
    const xs = chosenPins.map((pin) => pin.x)
    const ys = chosenPins.map((pin) => pin.y)
    const cx = (Math.min(...xs) + Math.max(...xs)) / 2
    const cy = (Math.min(...ys) + Math.max(...ys)) / 2
    const next = Math.min(view.zoom * 2, 256)
    handle.zoomTo(next)
    handle.panTo(cx - view.width / next / 2, cy - view.height / next / 2)
  }

  /** A new thread at the draft's point (or on its layer), by the host's person (CM-C5). */
  const post = (text: string) => {
    // The post closes its draft and opens its thread only if the person has not acted since:
    // every press on the canvas, pin click, Escape, Close, opened thread or new draft replaces
    // `state.draft`, so this draft's object still being there means nothing happened (no timing
    // involved).
    const posting = state.draft
    if (!posting) return
    const anchor: CommentAnchor =
      typeof posting.anchor === 'number' ? { ids: [String(posting.anchor)], page: String(inspect.page) } : { page: String(inspect.page), point: { x: posting.x, y: posting.y } }
    const who = editor.host.init.document.comments
    void run<{ id?: number }>('comment.add', { body: text, anchor, ...(who?.me ? { author: who.me } : {}), ...(who?.name ? { name: who.name } : {}) }).then(async (answer) => {
      await refresh()
      comments?.refresh()
      if (state.draft === posting) setState({ draft: null, open: typeof answer?.id === 'number' ? answer.id : null, posted: true })
    })
  }

  return (
    <>
      {shown
        ? createPortal(
            <div className="design-comment-layer" style={{ left: rect.left, top: rect.top, width: rect.width, height: rect.height }} data-testid="design-comment-layer">
              {pins.pins
                .filter((pin) => !clustered.has(pin.id) || pin.id === open)
                .sort((a, b) => Number(a.id === open) - Number(b.id === open))
                .map((pin) => {
                  const spot = spotOf(pin)
                  return (
                    <span
                      key={pin.id}
                      className="design-comment-pin"
                      data-open={pin.id === open || undefined}
                      data-resolved={pin.resolved || undefined}
                      style={{ left: spot.x - rect.left, top: spot.y - rect.top - PIN, cursor: dragAt?.id === pin.id ? 'grabbing' : 'pointer' }}
                      onPointerDown={pinDown(pin)}
                      data-testid={`design-comment-pin-${pin.id}`}
                    >
                      <ThreadMarker id={pin.id} initial={pin.initials} unread={pin.unread} open={pin.id === open && !presenting && !posted} />
                    </span>
                  )
                })}
              {pins.clusters.map((cluster) => {
                const at = toScreen(cluster.x, cluster.y)
                const count = cluster.ids.filter((id) => id !== open).length
                return (
                  <span key={cluster.ids.join(',')} className="design-comment-cluster" style={{ left: at.x - rect.left, top: at.y - rect.top - PIN }} onPointerDown={(event) => event.stopPropagation()} data-testid="design-comment-cluster">
                    <CommentMarker variant="pin" count={count} label={t('{n} comments', { n: cluster.ids.length })} onPress={() => zoomTo(cluster.ids)} />
                  </span>
                )
              })}
              {pendingBox ? (
                <span
                  className="design-comment-pending-box"
                  style={{
                    left: toScreen(pendingBox.x - area.x, pendingBox.y - area.y).x - rect.left,
                    top: toScreen(pendingBox.x - area.x, pendingBox.y - area.y).y - rect.top,
                    width: pendingBox.width * view.zoom,
                    height: pendingBox.height * view.zoom,
                  }}
                />
              ) : null}
              {pendingSpot ? (
                <span className="design-comment-pin design-comment-pending" data-testid="design-comment-pending" style={{ left: toScreen(pendingSpot.x - area.x, pendingSpot.y - area.y).x - rect.left, top: toScreen(pendingSpot.x - area.x, pendingSpot.y - area.y).y - rect.top - PIN }}>
                  <CommentMarker variant="pin" initial="+" selected />
                </span>
              ) : null}
              {draft ? (
                <span className="design-comment-pin" data-open="true" style={{ left: toScreen(draft.x - area.x, draft.y - area.y).x - rect.left, top: toScreen(draft.x - area.x, draft.y - area.y).y - rect.top - PIN }}>
                  <CommentMarker variant="pin" initial="+" selected />
                </span>
              ) : null}
            </div>,
            document.body,
          )
        : null}
      {placing
        ? createPortal(
            <div
              className="design-comment-place"
              style={{ left: rect.left, top: rect.top, width: rect.width, height: rect.height }}
              data-testid="design-comment-place"
              onMouseDown={(event) => event.preventDefault()}
              onPointerDown={(event) => {
                if (event.button !== 0) return
                // The press keeps the panel's field focused and does not reach the canvas.
                event.preventDefault()
                event.stopPropagation()
                answerPlace({ x: view.x + (event.clientX - rect.left) / view.zoom + area.x, y: view.y + (event.clientY - rect.top) / view.zoom + area.y })
              }}
            >
              <span className="design-comment-place-hint">{t('Click where the comment goes (Esc cancels)')}</span>
            </div>,
            document.body,
          )
        : null}
      {/* After posting, the canvas owns the next tool key. A marker opened by a press focuses its reply field. */}
      {justPosted && postedThread ? (
        <Popover spot={spotOf(justPosted)} rect={rect} testId="design-comment-thread" onClose={() => openThread(null)}>
          <Head title={postedThread.thread.anchor.label ?? t('Comment')} onClose={() => openThread(null)} />
          <CommentThread {...postedThread} autoFocus={false} onClose={() => openThread(null)} testId="design-comment" />
        </Popover>
      ) : null}
      {draft ? (
        <Popover spot={toScreen(draft.x - area.x, draft.y - area.y)} rect={rect} testId="design-comment-draft" onClose={() => setState({ open: null, draft: null })} focusField>
          <Head title={t('Comment')} onClose={() => setState({ draft: null })} />
          <CommentComposer key={`${draft.x},${draft.y}`} autoFocus placeholder={t('Add a comment')} people={comments?.panelProps.people} onSubmit={post} onCancel={() => setState({ open: null, draft: null })} testId="design-comment-draft-text" />
        </Popover>
      ) : null}
    </>
  )
}
