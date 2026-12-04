import { useEffect, useMemo, useRef } from 'react'
import { colourOf, kitLeases, withObjectLease, type HostConnection, type KitEngine, type KitSession } from '@kition/sdk/editor'
import { HeldEdit, installLeases, leaseDispatch, leaseHolds, scopeFor, type LeaseKit } from './leaseDispatch'
import type { DesignInspect } from './types'

type Session = KitSession<DesignInspect>

const KIT: LeaseKit = { kitLeases, withObjectLease, colourOf }

export const agentLeaseScope = (command: string, params: Record<string, unknown>, doc: KitEngine) => scopeFor(doc, { command, params })

/** Open a name field after its object grant arrives. Keep the grant while committing the
 * value and discard a pending grant if a newer field opens or the component unmounts. */
export function useRenameLease(host: HostConnection, doc: KitEngine | null) {
  const active = useRef<HeldEdit | null>(null)
  const close = () => {
    const previous = active.current
    active.current = null
    void previous?.end()
  }
  useEffect(() => close, [host, doc])
  const open = async (id: number, show: () => void) => {
    close()
    if (!doc || !host.init.capabilities.includes('lease')) { show(); return }
    const edit = new HeldEdit()
    active.current = edit
    const scope = await scopeFor(doc, { ids: [id] })
    if (active.current !== edit) return
    const granted = await edit.start(KIT, host, scope)
    if (granted && active.current === edit) show()
    else await edit.end()
  }
  const finish = (commit?: Promise<unknown>) => {
    const edit = active.current
    active.current = null
    if (commit) void commit.finally(() => edit?.end())
    else void edit?.end()
  }
  return { open, finish }
}

export function useDesignLeases(host: HostConnection, session: Session, t: (key: string, values?: Record<string, string | number>) => string) {
  const doc = session.doc
  const available = host.init.capabilities.includes('lease')
  const holds = useMemo(() => leaseHolds(), [doc])
  useEffect(() => available ? installLeases(kitLeases(host)) : undefined, [host, available])
  useEffect(() => () => { void holds.pointer.end(); void holds.vector.end(); void holds.scrub.end() }, [holds])
  const editing = session.state?.editing
  useEffect(() => { if (editing !== 'vector') void holds.vector.end() }, [editing, holds])
  const removed = session.state?.removedEdits ?? 0
  const notified = useRef({ doc, removed: 0 })
  useEffect(() => {
    if (notified.current.doc !== doc) notified.current = { doc, removed: 0 }
    if (removed > notified.current.removed) {
      host.notify({ level: 'info', title: t('lease.removed') })
      notified.current.removed = removed
    }
  }, [doc, host, removed, t])
  const { run, tool } = session
  const dispatch = useMemo(() => {
    if (!available || !doc) return null
    const now = () => (doc.info.inspected as DesignInspect | undefined)?.editing
    return leaseDispatch(host, { doc, run, tool }, now, holds, t, KIT)
  }, [available, doc, host, holds, run, tool, t])
  return {
    session: dispatch ? { ...session, run: dispatch.run, tool: dispatch.tool } : session,
    scrub: dispatch?.scrub ?? null,
  }
}
