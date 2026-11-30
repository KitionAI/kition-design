/**
 * The Comments panel (2.5 §17), in place of the Design panel while the Comment tool is on: the
 * header with Filter and sort (Open, Resolved, Only your threads, Unread, All comments; Sort by
 * date or page; Mark all as read), the search field, and one row per thread (unread dot, avatar,
 * author, age, up to three lines, frame · page · replies · Resolved). A row opens its thread and
 * centres its pin.
 */
import { useMemo, useRef, useState, useSyncExternalStore } from 'react'
import { useDesignKit, useQuery } from '../kit/hooks'
import { SearchIcon, SlidersHorizontalIcon } from '@kition/tessera/icons/react'
import { Button, IconButton, ListBox, TextInput, ContextMenu } from '@kition/tessera/ui'
import { menuRows, type MenuEntry } from '../ui/menuRows'
import { openThread, useOpenComment } from './CommentsLayer'
import './comments.css'
import { menuReturn } from '../kit/focus'

type Filter = 'open' | 'resolved' | 'mine' | 'unread' | 'all'
type Sort = 'date' | 'page'
type Message = { author: string; created: number; text: string }
type Thread = Message & { id: number; x: number; y: number; page: number; pageName?: string; frameName?: string; resolved: boolean; unread: boolean; replies: Message[] }

const FILTERS: Array<{ id: Filter; label: string }> = [
  { id: 'open', label: 'Open|comments' },
  { id: 'resolved', label: 'Resolved' },
  { id: 'mine', label: 'Only your threads' },
  { id: 'unread', label: 'Unread' },
  { id: 'all', label: 'All comments' },
]

// The panel's filter, sort and search outlive the panel (the tool comes and goes).
let view: { filter: Filter; sort: Sort; search: string } = { filter: 'open', sort: 'date', search: '' }
const listeners = new Set<() => void>()
const setView = (next: Partial<typeof view>) => {
  view = { ...view, ...next }
  listeners.forEach((listener) => listener())
}

/** An upstream label with a context suffix ("Open|comments") without it when untranslated. */
const shown = (text: string) => text.split('|')[0]

function ago(t: (key: string, values?: Record<string, string | number>) => string, created: number) {
  const d = Math.max(0, Math.floor(Date.now() / 1000) - created)
  if (d < 60) return t('now')
  if (d < 3600) return t('{n}m', { n: Math.floor(d / 60) })
  if (d < 86_400) return t('{n}h', { n: Math.floor(d / 3600) })
  if (d < 604_800) return t('{n}d', { n: Math.floor(d / 86_400) })
  return t('{n}w', { n: Math.floor(d / 604_800) })
}

export function CommentsPanel() {
  const designKit = useDesignKit()
  const { t, run, refresh, inspect } = designKit
  const state = useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => view,
  )
  const open = useOpenComment()
  const list = useQuery<{ comments: Thread[] }>('comments', { page: 'all', filter: state.filter, sort: state.sort, ...(state.search ? { query: state.search } : {}) })
  const any = useQuery<{ comments: Thread[] }>('comments', { page: 'all' })
  const pins = useQuery<{ pins: Array<{ author: string; color: string }> }>('commentPins', {})
  const colors = useMemo(() => new Map((pins?.pins ?? []).map((pin) => [pin.author, pin.color])), [pins])
  const [menuAt, setMenuAt] = useState<HTMLElement | null>(null)
  const filterButton = useRef<HTMLButtonElement>(null)
  const threads = list?.comments ?? []

  const items: MenuEntry[] = [
    ...FILTERS.map((filter) => ({ label: shown(t(filter.label)), checked: state.filter === filter.id, onSelect: () => setView({ filter: filter.id }) })),
    { type: 'separator' as const },
    { label: t('Sort by date'), checked: state.sort === 'date', onSelect: () => setView({ sort: 'date' }) },
    { label: t('Sort by page'), checked: state.sort === 'page', onSelect: () => setView({ sort: 'page' }) },
    { type: 'separator' as const },
    { label: t('Mark all as read'), onSelect: () => void run('comment.markRead', {}).then(() => refresh()) },
  ]

  const go = (thread: Thread) => {
    openThread(thread.id)
    // Centre its pin (upstream `comment.open {view: "center"}`; the canvas owns the view here).
    const handle = designKit.canvas.current
    const now = handle?.view()
    if (handle && now && thread.page === inspect.page) handle.panTo(thread.x - inspect.area.x - now.width / now.zoom / 2, thread.y - inspect.area.y - now.height / now.zoom / 2)
    else if (thread.page !== inspect.page) void run('page.select', { id: thread.page })
  }

  return (
    <div className="design-comments-panel" data-testid="design-comments-panel">
      <div className="design-comments-head">
        <span>{t('Comments')}</span>
        <IconButton size="2xs" icon={SlidersHorizontalIcon} label={t('Filter and sort')} ref={filterButton} data-tip={t('Filter and sort')} pressed={state.filter !== 'open'} onClick={() => setMenuAt(menuAt ? null : filterButton.current)} data-testid="design-comments-filter" tooltip="none" />
      </div>
      <div className="design-comments-search">
        <TextInput size="2xs" className="design-text" wrapperClassName="design-search" prefix={<SearchIcon size={12} />} clearable value={state.search} placeholder={t('Search comments')} aria-label={t('Search comments')} spellCheck={false} autoComplete="off" onChange={(event) => setView({ search: event.target.value })} data-testid="design-comments-search" />
      </div>
      {state.filter !== 'open' ? (
        <div className="design-comments-filter">
          <span>{shown(t(FILTERS.find((f) => f.id === state.filter)?.label ?? ''))}</span>
          <Button variant="link" size="2xs" onClick={() => setView({ filter: 'open' })}>
            {t('Show open')}
          </Button>
        </div>
      ) : null}
      {!threads.length ? (
        <div className="design-comments-empty">
          <strong>{t(any?.comments.length ? 'No matching comments' : 'No comments yet')}</strong>
          <span>{t(any?.comments.length ? 'Try another search or filter.' : 'Click anywhere on the canvas to leave one.')}</span>
        </div>
      ) : (
        <ListBox
          label={t('Comments')}
          className="design-comments-list"
          selectionFollowsFocus={false}
          selected={open != null ? [String(open)] : []}
          onSelect={(_keys, { key }) => {
            const thread = threads.find((one) => String(one.id) === key)
            if (thread) go(thread)
          }}
          groups={state.sort === 'page' ? [...new Map(threads.map((thread) => [String(thread.page), { key: String(thread.page), label: thread.pageName ?? '', className: 'design-comments-page' }])).values()] : undefined}
          rows={threads.map((thread) => {
            const meta = [thread.frameName, state.sort !== 'page' && thread.page !== inspect.page ? thread.pageName : null, thread.replies.length ? t('{n} replies', { n: thread.replies.length }) : null, thread.resolved ? t('Resolved') : null].filter(Boolean)
            const last = Math.max(thread.created, ...thread.replies.map((reply) => reply.created))
            return {
              key: String(thread.id),
              text: `${thread.author}: ${thread.text}`,
              group: state.sort === 'page' ? String(thread.page) : undefined,
              className: 'design-comments-row',
              testId: `design-comments-row-${thread.id}`,
              label: (
                <>
                  {thread.unread ? <span className="design-comments-unread" /> : null}
                  <span className="design-comment-avatar" style={{ width: 24, height: 24, background: colors.get(thread.author) ?? 'var(--design-success)', fontSize: 9, position: 'absolute', left: 16, top: 10 }}>
                    {thread.author.slice(0, 1).toUpperCase()}
                  </span>
                  <span className="design-comments-author" data-unread={thread.unread || undefined}>
                    {thread.author}
                  </span>
                  <span className="design-comments-age">{ago(t, last)}</span>
                  <span className="design-comments-text">{thread.text}</span>
                  {meta.length ? <span className="design-comments-meta">{meta.join(' · ')}</span> : null}
                </>
              ),
            }
          })}
        />
      )}
      {menuAt ? <ContextMenu anchor={menuAt} align="end" minWidth={200} portal returnFocus={menuReturn} onClose={() => setMenuAt(null)}>{menuRows(items)}</ContextMenu> : null}
    </div>
  )
}
