/**
 * The person's view of the design (Kit UI protocol section 7n, capability `view-state`; G7): the
 * page shown, the camera (`x`, `y`: the view's top-left corner in page coordinates; `zoom`), and
 * which comment threads the person has read (G6: read state is each person's own), kept by the
 * host per person and device, never in the file or the KDM state. Read when the design opens, before
 * the canvas fits it (a remembered page that is gone leaves the first page; its camera too);
 * written a second after the view stops changing, when the page changes, when the page goes away
 * and after each save (`useKitSession`'s `viewState`). Copied from Kition Board's
 * `web/src/board/viewState.ts`, with the read threads added.
 */
import { useCallback, useEffect, useRef, useState } from 'react'
import { readViewState, writeViewState, type HostConnection, type KitViewState } from '@kition/sdk/editor'

export type Camera = { x: number; y: number; zoom: number }
/** A thread read with this many messages: one that got more since is unread again. */
export type ReadThread = { id: string; messages: number }
export type DesignViewState = { v: 1; page?: string; camera?: Camera; read?: ReadThread[] }

/** How long the view rests before it is written, ms. */
export const VIEW_STATE_PAUSE_MS = 1000
/** Most read threads kept. */
const MOST_READ = 2000

const finite = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value)

/** A kept view state, or null for anything else (another version, a malformed one). */
export function parseViewState(state: unknown): DesignViewState | null {
  const value = state as { v?: unknown; page?: unknown; camera?: { x?: unknown; y?: unknown; zoom?: unknown }; read?: unknown } | null
  if (!value || typeof value !== 'object' || value.v !== 1) return null
  const out: DesignViewState = { v: 1 }
  if (typeof value.page === 'string' && value.page) out.page = value.page
  const camera = value.camera
  if (camera && finite(camera.x) && finite(camera.y) && finite(camera.zoom) && camera.zoom > 0) out.camera = { x: camera.x, y: camera.y, zoom: camera.zoom }
  if (Array.isArray(value.read)) {
    const read = value.read
      .filter((item): item is ReadThread => !!item && typeof (item as ReadThread).id === 'string' && (item as ReadThread).id !== '' && finite((item as ReadThread).messages))
      .slice(0, MOST_READ)
      .map(({ id, messages }) => ({ id, messages }))
    if (read.length) out.read = read
  }
  return out
}

/**
 * The threads to mark unread as a design opens (the engine reads every thread as read until told):
 * those the person had not read when the view was kept, new ones, and those with a message since.
 */
export function unreadSince(kept: readonly ReadThread[] | undefined, threads: readonly { id: string; unread: boolean; comments: readonly unknown[] }[]) {
  const counts = new Map((kept ?? []).map((item) => [item.id, item.messages]))
  return threads.filter((thread) => !thread.unread && counts.get(thread.id) !== thread.comments.length).map((thread) => thread.id)
}

/**
 * The threads to mark unread when no read state was kept for the person (a host that keeps no view
 * state, or a first open): every thread that has a message by someone else.
 */
export function unreadForNewcomer(threads: readonly { id: string; unread: boolean; comments: readonly unknown[] }[], me: string | undefined) {
  const others = (thread: { comments: readonly unknown[] }) => thread.comments.some((comment) => (comment as { author?: unknown } | null)?.author !== me || me === undefined)
  return threads.filter((thread) => !thread.unread && others(thread)).map((thread) => thread.id)
}

type Thread = { id: string; unread: boolean; comments: readonly unknown[] }

type Options = {
  host: HostConnection
  /** The open engine (a new one is a new document). */
  doc: unknown
  /** The design's pages and the page shown (ids as text), from the engine's `inspect()`. */
  pages: readonly string[] | null
  page: string | null
  /** Shows a page (`page.select`: view state, no edit). */
  activate: (page: string) => Promise<unknown>
  /** The canvas's camera now (page coordinates), or null before it is laid out. */
  camera: () => Camera | null
  /** The comment threads as the person sees them (their read state). */
  threads: () => readonly Thread[] | null
  /** Marks the threads the person has not read (`comment.markRead` with `read: false`, not an edit). */
  markUnread: (ids: string[]) => Promise<unknown>
}

export type DesignViewStateKeeper = {
  /** The kept view was read (and its page shown): the canvas may fit or place the view. */
  ready: boolean
  /** The camera to open with, once ready; null for the canvas's own (Zoom to fit). */
  camera: Camera | null
  /** The view moved or a thread was read: written once it rests. */
  moved: () => void
  /** The view as kept now, for `useKitSession`'s `viewState` (undefined until ready). */
  current: () => KitViewState | undefined
}

/** Reads the kept view as a design opens and keeps the person's view as it changes. */
export function useDesignViewState({ host, doc, pages, page, activate, camera, threads, markUnread }: Options): DesignViewStateKeeper {
  const path = host.init.document.path
  // A host that keeps no view state has nothing to read: the design opens as it always did.
  const keeps = host.files.viewState !== undefined
  const [restored, setRestored] = useState<{ doc: unknown; camera: Camera | null; read: ReadThread[] | null } | null>(null)
  const reading = useRef<unknown>(null)
  const wanted = useRef<string | null>(null)
  const latest = useRef({ page, camera, activate, threads, markUnread })
  latest.current = { page, camera, activate, threads, markUnread }
  const read = !keeps || (restored !== null && restored.doc === doc)
  const settled = useRef<unknown>(null)
  if (read && settled.current !== doc && (wanted.current === null || page === wanted.current)) settled.current = doc
  const ready = read && settled.current === doc
  const readyRef = useRef(ready)
  readyRef.current = ready

  // Read once per opened document; show the kept page when it is there.
  const known = pages !== null && pages.length > 0
  useEffect(() => {
    if (!keeps || !doc || !known || reading.current === doc) return
    reading.current = doc
    let current = true
    void (async () => {
      const kept = parseViewState((await readViewState(host.files, path).catch(() => null))?.state ?? null)
      const listed = kept?.page && pages?.includes(kept.page) ? kept.page : null
      if (listed && listed !== latest.current.page) {
        wanted.current = listed
        await latest.current.activate(listed).catch(() => {
          wanted.current = null
        })
      }
      if (current) setRestored({ doc, camera: kept?.camera && (!kept.page || listed || kept.page === latest.current.page) ? kept.camera : null, read: kept ? (kept.read ?? []) : null })
    })()
    return () => {
      current = false
      if (reading.current === doc) reading.current = null
    }
    // The pages are read once, as the document opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, host, keeps, known, path])

  // Once the threads are listed, those the person had not read (or that got a message since) are
  // unread again. With no kept read state (the engine reads every thread as read, and the file holds
  // nobody's), the threads with someone else's message are unread.
  const marked = useRef<unknown>(null)
  const listed = threads()
  const me = host.init.document.comments?.me ?? undefined
  useEffect(() => {
    if (!doc || marked.current === doc || !listed) return
    if (keeps && (!restored || restored.doc !== doc)) return
    marked.current = doc
    const kept = keeps ? restored?.read ?? null : null
    const ids = kept === null ? unreadForNewcomer(listed, me) : unreadSince(kept, listed)
    if (ids.length) void latest.current.markUnread(ids).catch(() => undefined)
  }, [doc, keeps, listed, me, restored])

  const current = useCallback((): KitViewState | undefined => {
    if (!readyRef.current) return undefined
    const shown = latest.current.page
    const view = latest.current.camera()
    const read = (latest.current.threads() ?? []).filter((thread) => !thread.unread).slice(0, MOST_READ).map((thread) => ({ id: thread.id, messages: thread.comments.length }))
    const state: DesignViewState = {
      v: 1,
      ...(shown ? { page: shown } : {}),
      ...(view ? { camera: { x: view.x, y: view.y, zoom: view.zoom } } : {}),
      ...(read.length ? { read } : {}),
    }
    return { state }
  }, [])

  const written = useRef<string | null>(null)
  const write = useCallback(() => {
    const value = keeps ? current() : undefined
    if (!value) return
    const text = JSON.stringify(value.state)
    if (text === written.current) return
    written.current = text
    void writeViewState(host.files, path, value).catch(() => false)
  }, [current, host, keeps, path])

  const timer = useRef<number | null>(null)
  const moved = useCallback(() => {
    if (!keeps || !readyRef.current) return
    if (timer.current !== null) window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => {
      timer.current = null
      write()
    }, VIEW_STATE_PAUSE_MS)
  }, [keeps, write])

  // Another page shown: written at once.
  useEffect(() => {
    if (ready) write()
  }, [page, ready, write])

  // The page going away (closed, reloaded, hidden): written at once.
  useEffect(() => {
    const away = () => {
      if (timer.current !== null) window.clearTimeout(timer.current)
      timer.current = null
      write()
    }
    const hidden = () => {
      if (document.visibilityState === 'hidden') away()
    }
    window.addEventListener('pagehide', away)
    document.addEventListener('visibilitychange', hidden)
    return () => {
      window.removeEventListener('pagehide', away)
      document.removeEventListener('visibilitychange', hidden)
      away()
    }
  }, [write])

  return { ready, camera: ready && restored !== null && restored.doc === doc ? restored.camera : null, moved, current }
}
