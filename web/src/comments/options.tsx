import { useMemo, useRef } from 'react'
import { usePresence, type CommentsOptions } from '@kition/sdk/editor'
import { Button, Select } from '@kition/tessera/ui'
import { useDesignKit } from '../kit/hooks'

type Reaction = { emoji: string; users: string[] }

/** The Design fields accompanying the shared thread data in the same comment.list answer. */
export type ListedThread = { id: number; unread: boolean; comments: { id: string; reactions: Reaction[] }[] }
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
  return useMemo<CommentsOptions>(() => ({
    revisionKey,
    selectionAnchor: async () => {
      const { inspect, query } = latest.current
      const first = inspect.selection[0]
      if (first === undefined) return null
      const node = await query<{ name?: string }>('node', { id: first }).catch(() => null)
      return { ids: [String(first)], page: String(inspect.page), ...(node?.name ? { label: node.name } : {}) }
    },
    markers: 'kit',
    defaultFilter: 'open',
    filters: ['open', 'resolved', ...(me ? ['mine' as const] : []), ...(me && people.length ? ['unread' as const] : []), 'all'],
    unreadIds: people.length ? listed.filter((thread) => thread.unread).map((thread) => String(thread.id)) : [],
    searchable: true,
    sort: 'newest',
    people,
    renderMentions: (insert) => (
      <Select size="2xs" aria-label={t('Mention')} value="" onChange={(event) => insert(`@${event.target.value} `)}>
        <option value="" disabled>@</option>
        {people.map((person) => <option key={person.id} value={person.name}>{person.name}</option>)}
      </Select>
    ),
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
