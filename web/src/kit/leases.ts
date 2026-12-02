import { useEffect, useMemo, useRef } from 'react'
import { kitLeases, withObjectLease, type HostConnection, type KitEngine, type KitSession, type LeaseOptions, type LeaseOutcome } from '@kition/sdk/editor'
import type { DesignInspect } from './types'

type Params = Record<string, unknown>
type Session = KitSession<DesignInspect>
type PageScope = { type: 'page' | 'object'; page: string; id?: string }

function collides(a: string, b: string) {
  if (a === b || a === '*' || b === '*') return true
  if (!a.startsWith('{') || !b.startsWith('{')) return false
  const left: PageScope = JSON.parse(a), right: PageScope = JSON.parse(b)
  return left.type === 'object' && right.type === 'object'
    ? left.id === right.id
    : left.page === right.page
}

const parts = (scope: string): string[] => scope.startsWith('[') ? JSON.parse(scope) : [scope]

async function scopeFor(doc: KitEngine, request: Params) {
  const scopes: string[] = JSON.parse(await doc.invoke<string>('collaborationScopes', JSON.stringify(request)))
  return scopes.length > 1 ? JSON.stringify(scopes) : scopes[0] ?? null
}

export const agentLeaseScope = (command: string, params: Params, doc: KitEngine) => scopeFor(doc, { command, params })

// The SDK requests one scope per operation. Expand the kit's multi-target requests on this
// connection. Complete every grant before the command runs, unwinding the prefix on refusal.
function install(host: HostConnection) {
  const store = kitLeases(host)
  const { acquire, release } = store
  const held = new Map<string, { count: number; grant: Extract<LeaseOutcome, { granted: true }> }>()
  let tail = Promise.resolve()
  const order = <T,>(fn: () => Promise<T>) => {
    const step = tail.then(fn)
    tail = step.then(() => {}, () => {})
    return step
  }
  const drop = async (keys: string[]) => {
    for (const key of keys) {
      const item = held.get(key)
      if (item && --item.count === 0) {
        held.delete(key)
        await release(key)
      }
    }
  }
  store.acquire = (scope, options) => order(async () => {
    if (!scope) return acquire(scope, options)
    const granted: string[] = []
    let result: LeaseOutcome = { granted: true, lease: null }
    try {
      for (const key of parts(scope)) {
        const other = store.list().find(item => !item.holder.self && collides(key, item.scope))
        const mine = held.get(key)
        result = other ? { granted: false, reason: 'held', holder: other.holder } : mine?.grant ?? await acquire(key, options)
        if (!result.granted) { await drop(granted); return result }
        if (mine) mine.count++
        else if (result.lease) held.set(key, { count: 1, grant: result })
        granted.push(key)
      }
      return result
    } catch (error) {
      await drop(granted)
      throw error
    }
  })
  store.release = scope => order(() => drop(parts(scope)))
  return () => { store.acquire = acquire; store.release = release; void order(() => Promise.all([...held.keys()].map(release))) }
}

class HeldEdit {
  private endEdit = () => {}
  private finished: Promise<unknown> = Promise.resolve()

  async start(host: HostConnection, scope: string | null): Promise<boolean> {
    await this.end()
    if (!scope) return true
    let ready!: (granted: boolean) => void
    const granted = new Promise<boolean>(resolve => { ready = resolve })
    const duration = new Promise<void>(resolve => { this.endEdit = resolve })
    this.finished = withObjectLease(host, scope, async () => {
      ready(true)
      await duration
    }).then(outcome => { if (!outcome.granted) ready(false) }, () => ready(false))
    return granted
  }

  end() {
    this.endEdit()
    return this.finished
  }
}

// A drag can enter a different frame after its first press. Keep the old grants until
// the gesture ends, adding only scopes that its latest preview needs.
class GestureLeases {
  private keys = new Set<string>()
  private edits: HeldEdit[] = []

  async extend(host: HostConnection, scope: string | null) {
    const extra = scope ? parts(scope).filter(key => !this.keys.has(key)) : []
    if (!extra.length) return true
    const edit = new HeldEdit()
    if (!await edit.start(host, JSON.stringify(extra))) return false
    extra.forEach(key => this.keys.add(key))
    this.edits.push(edit)
    return true
  }

  async end() {
    this.keys.clear()
    await Promise.all(this.edits.splice(0).map(edit => edit.end()))
  }
}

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
    const granted = await edit.start(host, scope)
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

const comments: LeaseOptions = { permission: 'comment' }

export function useDesignLeases(host: HostConnection, session: Session) {
  const doc = session.doc
  const available = host.init.capabilities.includes('lease')
  const holds = useMemo(() => ({ pointer: new GestureLeases(), vector: new HeldEdit(), scrub: new HeldEdit(), refused: false }), [doc])
  useEffect(() => available ? install(host) : undefined, [host, available])
  useEffect(() => () => { void holds.pointer.end(); void holds.vector.end(); void holds.scrub.end() }, [holds])
  const editing = session.state?.editing
  useEffect(() => { if (editing !== 'vector') void holds.vector.end() }, [editing, holds])
  const removed = session.state?.removedEdits ?? 0
  const notified = useRef({ doc, removed: 0 })
  useEffect(() => {
    if (notified.current.doc !== doc) notified.current = { doc, removed: 0 }
    if (removed > notified.current.removed) {
      host.notify({ level: 'info', title: 'The layer you were editing was removed' })
      notified.current.removed = removed
    }
  }, [doc, host, removed])
  const { run: send, tool: input } = session
  const calls = useMemo(() => {
    if (!available || !doc) return null
    const run: Session['run'] = async (command, params = {}, ...rest) => {
      const options = command.startsWith('comment.') ? comments : undefined
      const scope = await scopeFor(doc, { command, params })
      if (!scope) return send(command, params, ...rest)
      if (command === 'vector.edit.begin') {
        return await holds.vector.start(host, scope) ? send(command, params, ...rest) : null
      }
      let answer: Awaited<ReturnType<Session['run']>> = null
      await withObjectLease(host, scope, async () => { answer = await send(command, params, ...rest) }, options)
      return answer
    }
    const tool: Session['tool'] = async <R,>(name: Parameters<Session['tool']>[0], args: unknown[] = [], settled = false) => {
      const perform = () => input<R>(name, args, settled)
      if (name === 'pointer') {
        const pointer = JSON.parse(String(args[0]))
        if (pointer.action === 'down') {
          await holds.pointer.end()
          holds.refused = !await holds.pointer.extend(host, await scopeFor(doc, { pointer }))
          return holds.refused ? null : perform()
        }
        if (pointer.action === 'doubleClick') {
          const scope = await scopeFor(doc, { pointer })
          if (scope && !await holds.vector.start(host, scope)) return null
        }
        if (pointer.action === 'drag' || pointer.action === 'up') {
          try {
            if (holds.refused) return null
            if (!await holds.pointer.extend(host, await scopeFor(doc, { pointer }))) {
              holds.refused = true
              return await input<R>('toolKey', ['Escape', '{}', pointer.zoom], true)
            }
            return await perform()
          } finally {
            if (pointer.action === 'up' || holds.refused) await holds.pointer.end()
            if (pointer.action === 'up') holds.refused = false
          }
        }
      }
      if (name === 'toolKey') {
        const key = String(args[0])
        if (key === 'Escape') {
          try { return await perform() } finally { await holds.pointer.end(); holds.refused = false }
        }
        if ((key === 'Backspace' || key === 'Delete' || key === 'Enter' || key.startsWith('Arrow')) && (doc.info.inspected as DesignInspect).editing === 'none') {
          const scope = await scopeFor(doc, { key, mods: args[1] })
          if (key === 'Enter' && scope) {
            if (!await holds.vector.start(host, scope)) return null
            try { return await perform() } finally {
              if ((doc.info.inspected as DesignInspect).editing !== 'vector') await holds.vector.end()
            }
          }
          if (scope) {
            let result: R | null = null
            await withObjectLease(host, scope, async () => { result = await perform() })
            return result
          }
        }
      }
      return perform()
    }
    return { run, tool }
  }, [available, doc, host, holds, input, send])
  return {
    session: calls ? { ...session, ...calls } : session,
    scrub: useMemo(() => available && doc ? {
      begin: async () => holds.scrub.start(host, await scopeFor(doc, {})),
      end: () => holds.scrub.end(),
    } : null, [available, doc, host, holds]),
  }
}
