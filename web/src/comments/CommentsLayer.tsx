/**
 * Comments on the canvas (2.5 §17): pins and clusters from `query('commentPins')`, the thread
 * popover (header with Resolve, More and Close; messages with reactions and their own menus; a
 * reply composer with @mentions), and the draft composer. Pins show with the Comment tool, View ▸
 * Comments, or while a thread or draft is open. A click toggles a thread, dragging your own pin
 * moves it, a cluster zooms in; the Comment tool's press and `comment.add` without a body ask for a
 * draft (the `comment.add` request).
 */
import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore, type KeyboardEvent as ReactKeyboardEvent } from 'react'
import { createPortal } from 'react-dom'
import { useDesignKit, useQuery, useView } from '../kit/hooks'
import type { DesignKit } from '../kit/context'
import { useUiRequest } from '../kit/requests'
import { KeyboardReturn, useKeyboardReturn, menuReturn } from '../kit/focus'
import { ArrowUpIcon, CheckIcon, EllipsisIcon, FaceSlightlySmilingIcon, XIcon } from '@kition/tessera/icons/react'
import { Button, IconButton, Textarea, toast, ContextMenu, AnchoredPanel } from '@kition/tessera/ui'
import { menuRows, type MenuEntry } from '../ui/menuRows'
import { useProtoState } from '../prototype/store'
import './comments.css'
import { onSurface, usePressLayer } from '../canvas/input/order'

export type Pin = { id: number; author: string; initials: string; color: string; resolved: boolean; unread: boolean; mine: boolean; open: boolean; x: number; y: number }
type Pins = { visible: boolean; pins: Pin[]; clusters: Array<{ ids: number[]; x: number; y: number }>; pinSize: number }
type Reaction = { emoji: string; users?: string[]; count?: number }
type Message = { author: string; created: number; edited: number; text: string; reactions: Reaction[] }
export type Thread = Message & { id: number; x: number; y: number; resolved: boolean; unread: boolean; replies: Message[]; link: string; frameName?: string; pageName?: string }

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

/**
 * Closes thread `id` if it is still the open one: for an answer that arrives after the person may
 * have opened another thread or started a draft, which it must leave alone.
 */
function closeThread(id: number) {
  if (state.open === id) openThread(null)
}

const EMOJI = ['👍', '❤️', '😂', '🎉', '👀', '🙏', '🔥', '✅']
const PIN = 28
const POPOVER_W = 300

/** "now", "5m", "3h", "2d", "1w" (upstream `ago`). */
function ago(designKit: DesignKit, created: number) {
  const d = Math.max(0, Math.floor(Date.now() / 1000) - created)
  if (d < 60) return designKit.t('now')
  if (d < 3600) return designKit.t('{n}m', { n: Math.floor(d / 60) })
  if (d < 86_400) return designKit.t('{n}h', { n: Math.floor(d / 3600) })
  if (d < 604_800) return designKit.t('{n}d', { n: Math.floor(d / 86_400) })
  return designKit.t('{n}w', { n: Math.floor(d / 604_800) })
}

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

/** A message's text with @mentions in semibold `accent_text`. */
function Body({ text, people }: { text: string; people: string[] }) {
  const parts = useMemo(() => {
    const names = [...people].sort((a, b) => b.length - a.length).map((name) => name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
    if (!names.length) return [text]
    return text.split(new RegExp(`(@(?:${names.join('|')}))`, 'g'))
  }, [people, text])
  return (
    <div className="design-comment-body">
      {parts.map((part, index) => (part.startsWith('@') && people.includes(part.slice(1)) ? <b key={index}>{part}</b> : <span key={index}>{part}</span>))}
    </div>
  )
}

function Avatar({ name, color, size }: { name: string; color?: string; size: number }) {
  return (
    <span className="design-comment-avatar" style={{ width: size, height: size, background: color ?? 'var(--design-success)', fontSize: size <= 18 ? 8 : 9 }}>
      {name.slice(0, 1).toUpperCase()}
    </span>
  )
}

/**
 * The composer (frame `field`, r6; text regular 12; a 24 px round send button, ACCENT with text):
 * Enter posts, Shift+Enter breaks the line; typing `@` offers people (arrows, Enter or Tab inserts).
 */
function Composer({ placeholder, people, me, onPost, initial = '', testId, onEscape, focus = true }: { placeholder: string; people: string[]; me: string; onPost: (text: string) => void; initial?: string; testId?: string; onEscape?: () => void; focus?: boolean }) {
  const { t } = useDesignKit()
  const [text, setText] = useState(initial)
  const [pick, setPick] = useState(0)
  const area = useRef<HTMLTextAreaElement>(null)
  // A reply or a new comment's field takes the keyboard as its popover shows (the popover's
  // `initialFocus`); an edit's field, shown inside an open popover, as it appears.
  // Posted or closed, the keyboard goes back to the canvas.
  useKeyboardReturn()
  const mention = /@([^\s@]*)$/.exec(text)
  const matches = mention ? people.filter((name) => name !== me && name.toLowerCase().startsWith(mention[1].toLowerCase())).slice(0, 6) : []
  const insert = (name: string) => {
    if (!mention) return
    setText(`${text.slice(0, mention.index)}@${name} `)
    setPick(0)
    area.current?.focus()
  }
  const post = () => {
    const value = text.trim()
    if (!value) return
    onPost(value)
    setText('')
  }
  const keyDown = (event: ReactKeyboardEvent<HTMLTextAreaElement>) => {
    if (matches.length) {
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        setPick((now) => (now + (event.key === 'ArrowDown' ? 1 : matches.length - 1)) % matches.length)
        event.preventDefault()
        return
      }
      if (event.key === 'Enter' || event.key === 'Tab') {
        insert(matches[Math.min(pick, matches.length - 1)])
        event.preventDefault()
        return
      }
      if (event.key === 'Escape') {
        setText(`${text} `)
        event.preventDefault()
        event.stopPropagation()
        return
      }
    }
    if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault()
      post()
    } else if (event.key === 'Escape' && onEscape) {
      event.preventDefault()
      event.stopPropagation()
      onEscape()
    }
  }
  return (
    <div className="design-comment-composer">
      <Textarea ref={area} size="xs" autoSize={{ minRows: 1, maxRows: 6 }} rows={1} autoFocus={focus} value={text} placeholder={placeholder} aria-label={placeholder} onChange={(event) => setText(event.target.value)} onKeyDown={keyDown} data-testid={testId} />
      <IconButton size="2xs" icon={ArrowUpIcon} label={t('Post')} tooltip="none" className="design-comment-send" data-on={text.trim() ? true : undefined} data-tip={t('Post')} onClick={post} data-testid={testId ? `${testId}-send` : undefined} />
      {matches.length ? (
        <div className="design-comment-mentions" role="listbox">
          {matches.map((name, index) => (
            <div key={name} role="option" aria-selected={index === pick} data-active={index === pick || undefined} onPointerDown={(event) => event.preventDefault()} onClick={() => insert(name)}>
              <Avatar name={name} size={18} />
              <span>{name}</span>
            </div>
          ))}
        </div>
      ) : null}
    </div>
  )
}

/** One message: avatar, author, age; on hover Add reaction and (own) More; reactions; edit mode. */
function MessageView({ thread, message, index, people, me, colors }: { thread: Thread; message: Message; index: number; people: string[]; me: string; colors: ReadonlyMap<string, string> }) {
  const designKit = useDesignKit()
  const { t, run } = designKit
  const [editing, setEditing] = useState(false)
  const [menu, setMenu] = useState<HTMLElement | null>(null)
  const [react, setReact] = useState<HTMLElement | null>(null)
  const reply = index === 0 ? {} : { comment: index - 1 }
  const when = message.edited > 0 ? t('{when} · edited', { when: ago(designKit, message.created) }) : ago(designKit, message.created)
  const mine = message.author === me
  const items: MenuEntry[] = [
    { label: t('Edit'), onSelect: () => setEditing(true) },
    { label: t(index === 0 ? 'Delete thread' : 'Delete'), onSelect: () => void run('comment.delete', { id: thread.id, ...reply }).then(() => index === 0 && closeThread(thread.id)) },
  ]
  return (
    <div className="design-comment-message" data-testid="design-comment-message">
      <div className="design-comment-meta">
        <Avatar name={message.author} color={colors.get(message.author)} size={24} />
        <span className="design-comment-author">{message.author}</span>
        <span className="design-comment-age">{when}</span>
        <span className="design-comment-tools">
          <IconButton size="3xs" icon={FaceSlightlySmilingIcon} label={t('Add reaction')} data-tip={t('Add reaction')} onClick={(event) => setReact(react ? null : event.currentTarget)} tooltip="none" />
          {mine ? (
            <IconButton size="3xs" icon={EllipsisIcon} label={t('More')} data-tip={t('More')} onClick={(event) => setMenu(menu ? null : event.currentTarget)} tooltip="none" />
          ) : null}
        </span>
      </div>
      {editing ? (
        <div style={{ marginLeft: 36 }}>
          <Composer placeholder={t('Edit comment')} people={people} me={me} initial={message.text} onPost={(text) => void run('comment.edit', { id: thread.id, body: text, ...reply }).then(() => setEditing(false))} onEscape={() => setEditing(false)} />
          <div className="design-comment-hint">{t('Enter to save · Esc to cancel')}</div>
        </div>
      ) : (
        <Body text={message.text} people={people} />
      )}
      {message.reactions.length ? (
        <div className="design-comment-reactions">
          {message.reactions.map((reaction) => {
            const users = reaction.users ?? []
            const on = users.includes(me)
            return (
              <Button key={reaction.emoji} size="3xs" variant="ghost" className="design-comment-chip" aria-pressed={on} data-on={on || undefined} data-tip={users.join(', ')} onClick={() => void run('comment.react', { id: thread.id, emoji: reaction.emoji, ...reply })}>
                <span>{reaction.emoji}</span>
                <span>{reaction.count ?? users.length}</span>
              </Button>
            )
          })}
        </div>
      ) : null}
      {menu ? <ContextMenu anchor={menu} align="end" minWidth={160} portal returnFocus={menuReturn} onClose={() => setMenu(null)}>{menuRows(items)}</ContextMenu> : null}
      {react ? (
        <ReactionPicker
          anchor={react}
          mine={message.reactions.filter((r) => (r.users ?? []).includes(me)).map((r) => r.emoji)}
          onPick={(emoji) => {
            setReact(null)
            void run('comment.react', { id: thread.id, emoji, ...reply })
          }}
          onClose={() => setReact(null)}
        />
      ) : null}
    </div>
  )
}

function ReactionPicker({ anchor, mine, onPick, onClose }: { anchor: HTMLElement; mine: string[]; onPick: (emoji: string) => void; onClose: () => void }) {
  const items: MenuEntry[] = [
    {
      type: 'custom',
      render: () => (
        <div className="design-comment-emoji">
          {EMOJI.map((emoji) => (
            <Button key={emoji} variant="ghost" className="design-comment-emoji-cell" aria-label={emoji} aria-pressed={mine.includes(emoji)} data-on={mine.includes(emoji) || undefined} onClick={() => onPick(emoji)}>
              {emoji}
            </Button>
          ))}
        </div>
      ),
    },
  ]
  return <ContextMenu anchor={anchor} portal returnFocus={menuReturn} onClose={onClose}>{menuRows(items)}</ContextMenu>
}

/**
 * The thread or draft popover: width 300 at the spot + (36, −28), flipped left when it would leave
 * the canvas; Tessera's `AnchoredPanel` at that corner (a rectangle anchor), on the layer stack.
 * Escape closes it (a composer's mention list and an edit take it first); a press on the canvas
 * closes it through the canvas's press order (`usePressLayer`), a press elsewhere does not. Its
 * presses are its own: they do not reach the canvas under it.
 */
function Popover({ spot, rect, children, testId, onClose, focusField = false }: { spot: { x: number; y: number }; rect: DOMRect; children: React.ReactNode; testId: string; onClose: () => void; /** Its composer's field takes the keyboard as it shows. */ focusField?: boolean }) {
  let left = spot.x + 36
  if (left + POPOVER_W > rect.right) left = spot.x - 308
  const top = Math.max(rect.top + 8, Math.min(spot.y - 28, rect.bottom - 200))
  const corner = useMemo(() => ({ left, top, right: left, bottom: top }), [left, top])
  return (
    <span className="design-panel-presses" onPointerDown={(event) => event.stopPropagation()}>
      <AnchoredPanel open anchor={corner} offset={0} flip={false} closeOnPressOutside={false} onClose={onClose} initialFocus={focusField ? '.design-comment-composer textarea' : undefined} ownKeys width={POPOVER_W} className="design-comment-popover" testId={testId}>
        <KeyboardReturn />
        {children}
      </AnchoredPanel>
    </span>
  )
}

/** A pin's face: the author's initials on their colour, the unread dot, the resolved check. */
export function PinFace({ pin }: { pin: Pick<Pin, 'initials' | 'color' | 'resolved' | 'unread'> }) {
  return (
    <>
      <span className="design-comment-pin-avatar" style={{ background: pin.resolved ? '#969696' : pin.color }}>
        {pin.initials}
      </span>
      {pin.unread ? <span className="design-comment-pin-unread" /> : null}
      {pin.resolved ? (
        <span className="design-comment-pin-check">
          <CheckIcon size={10} />
        </span>
      ) : null}
    </>
  )
}

/**
 * An open thread's popover at `spot` (page pixels; it flips left inside `rect`): the header with
 * Resolve, More and Close, the messages and the reply composer. The canvas and the presenter show it.
 */
export function ThreadPopover({ thread, spot, rect, people, me, colors, focusReply = true }: { thread: Thread; spot: { x: number; y: number }; rect: DOMRect; people: string[]; me: string; colors: ReadonlyMap<string, string>; focusReply?: boolean }) {
  const designKit = useDesignKit()
  const { t, run, refresh } = designKit
  const [moreAt, setMoreAt] = useState<HTMLElement | null>(null)
  const after = async (promise: Promise<unknown>) => {
    await promise
    await refresh()
  }
  const moreItems: MenuEntry[] = [
    { label: t('Mark as unread'), onSelect: () => void after(run('comment.markRead', { id: thread.id, read: false })).then(() => closeThread(thread.id)) },
    {
      label: t('Copy link'),
      onSelect: () =>
        void navigator.clipboard
          .writeText(thread.link)
          .then(() => toast.info(t('Link copied')))
          .catch(() => undefined),
    },
    { label: t(thread.resolved ? 'Mark as unresolved' : 'Mark as resolved'), onSelect: () => void after(run('comment.resolve', { id: thread.id, resolved: !thread.resolved })) },
    ...(thread.author === me ? [{ label: t('Delete thread'), onSelect: () => void after(run('comment.delete', { id: thread.id })).then(() => closeThread(thread.id)) }] : []),
  ]
  return (
    <Popover spot={spot} rect={rect} testId="design-comment-thread" onClose={() => openThread(null)} focusField={focusReply}>
      <div className="design-comment-head">
        <span>{t('Comment')}</span>
        <IconButton size="2xs" icon={CheckIcon} label={t(thread.resolved ? 'Unresolve' : 'Resolve')} data-tip={t(thread.resolved ? 'Unresolve' : 'Resolve')} pressed={thread.resolved} onClick={() => void after(run('comment.resolve', { id: thread.id, resolved: !thread.resolved }))} data-testid="design-comment-resolve" tooltip="none" />
        <IconButton size="2xs" icon={EllipsisIcon} label={t('More')} data-tip={t('More')} onClick={(event) => setMoreAt(moreAt ? null : event.currentTarget)} data-testid="design-comment-more" tooltip="none" />
        <IconButton size="2xs" icon={XIcon} label={t('Close')} data-tip={t('Close')} onClick={() => openThread(null)} data-testid="design-comment-close" tooltip="none" />
      </div>
      <div className="design-comment-messages">
        {[thread, ...thread.replies].map((message, index) => (
          <MessageView key={`${index}:${message.created}`} thread={thread} message={message} index={index} people={people} me={me} colors={colors} />
        ))}
      </div>
      <Composer key={thread.id} placeholder={t('Reply')} people={people} me={me} onPost={(text) => void after(run('comment.reply', { id: thread.id, body: text }))} testId="design-comment-composer" focus={focusReply} />
      {moreAt ? <ContextMenu anchor={moreAt} align="end" minWidth={180} portal returnFocus={menuReturn} onClose={() => setMoreAt(null)}>{menuRows(moreItems)}</ContextMenu> : null}
    </Popover>
  )
}

export function CommentsLayer() {
  const designKit = useDesignKit()
  const { t, run, inspect, refresh } = designKit
  const { open, draft, posted } = useCommentState()
  const { view, rect } = useSurface()
  const zoom = view ? Math.round(view.zoom * 1000) / 1000 : 1
  const pins = useQuery<Pins>('commentPins', { zoom, ...(open !== null ? { open } : {}) })
  const comments = useQuery<{ comments: Thread[] }>('comments', {}, { skip: open === null })
  const people = useQuery<{ people: string[]; you: string }>('commentPeople', {}, { skip: open === null && draft === null })
  const presenting = useProtoState((p) => p.player?.mode === 'present')
  const drag = useRef<{ id: number; x: number; y: number; moved: boolean } | null>(null)
  const [dragAt, setDragAt] = useState<{ id: number; dx: number; dy: number } | null>(null)

  // The engine asks: open a thread (a link, `comment.goto`), or start a draft (the Comment tool's
  // press at a point, or `comment.add` without a body: at its point, else on the selection's corner,
  // pinned to the first selected layer).
  useUiRequest('comment.goto', (data) => {
    const id = (data as { id?: unknown })?.id
    if (typeof id === 'number') openThread(id)
  })
  useUiRequest('comment.add', (data) => {
    const at = data as { x?: number; y?: number; anchor?: number | boolean }
    const anchor = typeof at?.anchor === 'number' || typeof at?.anchor === 'boolean' ? at.anchor : undefined
    if (typeof at?.x === 'number' && typeof at.y === 'number') {
      setState({ draft: { x: at.x, y: at.y, ...(anchor === undefined ? {} : { anchor }) }, open: null })
      return
    }
    const bounds = designKit.inspect.selectionBounds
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

  // Opening an unread thread reads it.
  const thread = comments?.comments.find((c) => c.id === open) ?? null
  useEffect(() => {
    if (thread?.unread) void run('comment.markRead', { id: thread.id })
  }, [run, thread?.id, thread?.unread])

  if (!view || !rect || !pins) return null
  const shown = pins.visible || inspect.tool === 'comment' || open !== null || draft !== null
  const area = inspect.area
  const toScreen = (x: number, y: number) => ({ x: rect.left + (x - view.x) * view.zoom, y: rect.top + (y - view.y) * view.zoom })
  const me = people?.you ?? 'You'
  const names = people?.people ?? []
  const after = async (promise: Promise<unknown>) => {
    await promise
    await refresh()
  }

  const clustered = new Set(pins.clusters.flatMap((c) => c.ids))
  // Each author's colour, as the pins draw it.
  const colors = new Map(pins.pins.map((pin) => [pin.author, pin.color]))
  const openPin = pins.pins.find((pin) => pin.id === open)
  const spotOf = (pin: Pin) => {
    const at = toScreen(pin.x, pin.y)
    return dragAt?.id === pin.id ? { x: at.x + dragAt.dx, y: at.y + dragAt.dy } : at
  }

  const pinDown = (pin: Pin) => (event: React.PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0) return
    event.stopPropagation()
    event.preventDefault()
    const target = event.currentTarget
    target.setPointerCapture(event.pointerId)
    drag.current = { id: pin.id, x: event.clientX, y: event.clientY, moved: false }
    const move = (e: PointerEvent) => {
      const now = drag.current
      if (!now || !pin.mine) return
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
        const x = pin.x + (e.clientX - now.x) / view.zoom + area.x
        const y = pin.y + (e.clientY - now.y) / view.zoom + area.y
        void after(run('comment.move', { id: pin.id, x, y }))
      } else openThread(open === pin.id ? null : pin.id)
    }
    target.addEventListener('pointermove', move)
    target.addEventListener('pointerup', up)
    target.addEventListener('pointercancel', cancel)
    target.addEventListener('lostpointercapture', cancel)
  }

  const zoomTo = (ids: number[]) => {
    const handle = designKit.canvas.current
    const chosen = pins.pins.filter((pin) => ids.includes(pin.id))
    if (!handle || !chosen.length) return
    const xs = chosen.map((pin) => pin.x)
    const ys = chosen.map((pin) => pin.y)
    const cx = (Math.min(...xs) + Math.max(...xs)) / 2
    const cy = (Math.min(...ys) + Math.max(...ys)) / 2
    const next = Math.min(view.zoom * 2, 256)
    handle.zoomTo(next)
    handle.panTo(cx - view.width / next / 2, cy - view.height / next / 2)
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
                    <button
                      key={pin.id}
                      type="button"
                      className="design-comment-pin"
                      data-open={pin.id === open || undefined}
                      data-resolved={pin.resolved || undefined}
                      style={{ left: spot.x - rect.left, top: spot.y - rect.top - PIN, cursor: dragAt?.id === pin.id ? 'grabbing' : 'pointer' }}
                      aria-label={`${pin.author}: ${t('Comment')}`}
                      onPointerDown={pinDown(pin)}
                      data-testid={`design-comment-pin-${pin.id}`}
                    >
                      <PinFace pin={pin} />
                    </button>
                  )
                })}
              {pins.clusters.map((cluster) => {
                const at = toScreen(cluster.x, cluster.y)
                const count = String(cluster.ids.filter((id) => id !== open).length)
                const width = PIN + 7 * (count.length - 1)
                return (
                  <button
                    key={cluster.ids.join(',')}
                    type="button"
                    className="design-comment-cluster"
                    style={{ left: at.x - rect.left, top: at.y - rect.top - PIN, width }}
                    aria-label={t('{n} comments', { n: cluster.ids.length })}
                    onPointerDown={(event) => event.stopPropagation()}
                    onClick={() => zoomTo(cluster.ids)}
                    data-testid="design-comment-cluster"
                  >
                    <span className="design-comment-cluster-back" />
                    <span className="design-comment-cluster-front">
                      <span>{count}</span>
                    </span>
                  </button>
                )
              })}
              {draft ? <span className="design-comment-pin" data-open="true" style={{ left: toScreen(draft.x - area.x, draft.y - area.y).x - rect.left, top: toScreen(draft.x - area.x, draft.y - area.y).y - rect.top - PIN }}><span className="design-comment-draft-dot" /></span> : null}
            </div>,
            document.body,
          )
        : null}
      {thread && openPin && !presenting ? <ThreadPopover thread={thread} spot={spotOf(openPin)} rect={rect} people={names} me={me} colors={colors} focusReply={!posted} /> : null}
      {draft ? (
        <Popover spot={toScreen(draft.x - area.x, draft.y - area.y)} rect={rect} testId="design-comment-draft" onClose={() => setState({ open: null, draft: null })} focusField>
          <div className="design-comment-head">
            <span>{t('Comment')}</span>
            <IconButton size="2xs" icon={XIcon} label={t('Close')} data-tip={t('Close')} onClick={() => setState({ draft: null })} tooltip="none" />
          </div>
          <Composer
            placeholder={t('Add a comment')}
            people={names}
            me={me}
            onPost={(text) => {
              // The post closes its draft and opens its thread only if the person has not acted
              // since: every press on the canvas, pin click, Escape, Close, opened thread or new
              // draft replaces `state.draft`, so this draft's object still being there means
              // nothing happened (no timing involved).
              const posting = draft
              void run<{ id?: number }>('comment.add', { x: posting.x, y: posting.y, body: text, anchor: posting.anchor ?? true }).then(async (answer) => {
                await refresh()
                if (state.draft === posting) setState({ draft: null, open: typeof answer?.id === 'number' ? answer.id : null, posted: true })
              })
            }}
            testId="design-comment-draft-text"
          />
        </Popover>
      ) : null}
    </>
  )
}
