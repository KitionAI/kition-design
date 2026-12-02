import { useEffect, useMemo, useState } from 'react'
import { CollaborationOverlay, useHistoryAuthors, useLeases, usePresence, type CollaborationLocate, type KitPresence, type PresenceRect } from '@kition/sdk/editor'
import { useDesignKit, useView } from '../kit/context'

type Target = Parameters<CollaborationLocate>[0]

export function DesignCollaboration() {
  const { editor, doc, revision } = useDesignKit()
  const view = useView()
  const host = editor.host
  const [local, setLocal] = useState<KitPresence>({ selection: [] })
  const { peers, available } = usePresence(host, { ...local, viewport: view && { x: view.x, y: view.y, zoom: view.zoom } })
  const { leases } = useLeases()
  const authors = useHistoryAuthors(host.historyAuthors)
  const current = editor.session.change.revision
  useEffect(() => {
    if (!doc || !available) return
    let active = true
    void doc.invoke<string>('collaborationPresence').then(raw => {
      if (active) setLocal(JSON.parse(raw))
    }).catch(() => undefined)
    return () => { active = false }
  }, [doc, available, current, revision])

  const targets: Target[] = []
  for (const peer of peers) {
    targets.push(...peer.selection)
    if (peer.caret) targets.push(peer.caret)
    if (peer.textRange) targets.push(peer.textRange, peer.textRange.focus)
  }
  for (const lease of leases) if (!lease.holder.self) targets.push(lease.scope)
  for (const entry of authors) targets.push(...entry.objects)
  const keys = JSON.stringify([...new Set(targets.map(t => JSON.stringify(t)))])
  const [geometry, setGeometry] = useState(new Map<string, PresenceRect[]>())
  useEffect(() => {
    if (!doc || keys === '[]') return
    let active = true
    const names: string[] = JSON.parse(keys)
    void doc.invoke<string>('collaborationPlaces', JSON.stringify(names.map(s => JSON.parse(s)))).then(raw => {
      const rects: PresenceRect[][] = JSON.parse(raw)
      if (active) setGeometry(new Map(names.map((s, i) => [s, rects[i] ?? []])))
    }).catch(() => { if (active) setGeometry(new Map()) })
    return () => { active = false }
  }, [keys, doc, current, revision])
  const locate = useMemo<CollaborationLocate>(() => target => {
    if (!view) return null
    return (geometry.get(JSON.stringify(target)) ?? []).flatMap(rect => {
      const x = Math.max(0, (rect.x - view.x) * view.zoom), y = Math.max(0, (rect.y - view.y) * view.zoom)
      const right = Math.min(view.width, (rect.x + rect.width - view.x) * view.zoom)
      const bottom = Math.min(view.height, (rect.y + rect.height - view.y) * view.zoom)
      return right > x && bottom > y ? [{ x, y, width: right - x, height: bottom - y }] : []
    })
  }, [view, geometry])
  return <CollaborationOverlay locate={locate} />
}
