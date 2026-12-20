import { useMemo, useRef } from 'react'
import { usePresence, type CommentsOptions } from '@kition/sdk/editor'
import { Button, Select } from '@kition/tessera/ui'
import { useDesignKit } from '../kit/hooks'
import { askPlace, takeCommentPoint, type PagePoint } from './place'

type Reaction = { emoji: string; users: string[] }

/** The Design fields accompanying the shared thread data in the same comment.list answer. */
export type ListedThread = { id: string; unread: boolean; comments: { id: string; reactions: Reaction[] }[] }
const EMOJI = ['👍', '❤️', '😂', '🎉', '👀', '🙏', '🔥', '✅']

export function useCommentOptions(listed: ListedThread[]): CommentsOptions {
  const kit = useDesignKit()
  const latest = useRef(kit)
  latest.current = kit
  const { host } = kit.editor
  const { peers } = usePresence(host)
  const people = useMemo(() => peers.map(({ principal, name }) => ({ id: principal, name: name || principal })), [peers])
  const me = host.init.document.comments?.me
  const canReact = Boolean(me && host.init.document.comments?.canComment)
  const { t, run } = kit
  const revisionKey = kit.inspect.contentRevision
  /** A thread at a page point, named after the frame under it (or the page). */
  const pointAnchor = async (at: PagePoint) => {
    const { inspect, query } = latest.current
    const under = await query<{ layers?: { name: string; kind: string }[] }>('layersAt', { x: at.x - inspect.area.x, y: at.y - inspect.area.y }).catch(() => null)
    const label = under?.layers?.find((layer) => layer.kind === 'frame' || layer.kind === 'section')?.name ?? inspect.pages.find((one) => one.id === inspect.page)?.name
    return { page: String(inspect.page), point: { x: at.x, y: at.y }, ...(label ? { label } : {}) }
  }
  return useMemo<CommentsOptions>(() => ({
    revisionKey,
    // New Comment goes on what is selected (rules H1 and H2 of the comments by hand): the words
    // selected in a text layer (the thread on the layer, the words its `quote`), else the selected
    // layer (the engine keeps one layer per thread: the first, named in the field), else the point
    // a right-click on the empty canvas opened its menu at, else a place the person presses.
    selectionAnchor: async () => {
      const { inspect, query } = latest.current
      const page = String(inspect.page)
      const at = takeCommentPoint() ?? null
      if (at) return pointAnchor(at)
      const edit = inspect.editing === 'text' ? inspect.textEdit : null
      if (edit && edit.anchor !== edit.caret) {
        const node = await query<{ name?: string; characters?: string }>('node', { id: edit.id }).catch(() => null)
        const quote = [...(node?.characters ?? '')].slice(Math.min(edit.anchor, edit.caret), Math.max(edit.anchor, edit.caret)).join('')
        return { ids: [String(edit.id)], page, ...(node?.name ? { label: node.name } : {}), ...(quote.trim() ? { quote } : {}) }
      }
      const first = inspect.selection[0]
      if (first !== undefined) {
        const node = await query<{ name?: string }>('node', { id: first }).catch(() => null)
        const count = inspect.selection.length
        const label = node?.name ? (count > 1 ? latest.current.t('{name} (the first of {n} selected layers)', { name: node.name, n: count }) : node.name) : undefined
        return { ids: [String(first)], page, ...(label ? { label } : {}) }
      }
      const pressed = await askPlace()
      return pressed ? pointAnchor(pressed) : null
    },
    markers: 'kit',
    defaultFilter: 'open',
    filters: ['open', 'resolved', ...(me ? ['mine' as const] : []), ...(me && people.length ? ['unread' as const] : []), 'all'],
    unreadIds: people.length ? listed.filter((thread) => thread.unread).map((thread) => String(thread.id)) : [],
    searchable: true,
    sort: 'newest',
    // The shared fields list these people after `@`; Mine also holds the threads mentioning me.
    people,
    renderReactions: (thread, comment) => {
      const message = listed.find((item) => String(item.id) === thread.id)?.comments.find((item) => item.id === comment.id)
      const react = (emoji: string) => void run('comment.react', { id: thread.id, comment: comment.id, emoji, author: me })
      return (
        <span onClick={(event) => event.stopPropagation()}>
          {message?.reactions.map(({ emoji, users }) => kit.readOnly && !canReact ? (
            <span key={emoji} title={users.join(', ')}>{emoji} {users.length}</span>
          ) : (
            <Button key={emoji} variant="ghost" size="2xs" disabled={!canReact} aria-pressed={Boolean(me && users.includes(me))} title={users.join(', ')} onClick={() => react(emoji)}>
              {emoji} {users.length}
            </Button>
          ))}
          {canReact ? <Select size="2xs" aria-label={t('Add reaction')} value="" onChange={(event) => react(event.target.value)}>
            <option value="" disabled>{t('Add reaction')}</option>
            {EMOJI.map((emoji) => <option key={emoji}>{emoji}</option>)}
          </Select> : null}
        </span>
      )
    },
    // comment.goto also records a read receipt. Viewer rows open via the local selection.
    ...(!kit.readOnly || canReact ? { onActivate: (thread) => void run('comment.goto', { id: thread.id, view: 'center', author: me }) } : {}),
  }), [kit.readOnly, canReact, listed, me, people, revisionKey, run, t])
}
