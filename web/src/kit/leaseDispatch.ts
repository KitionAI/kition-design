/**
 * The lease dispatch of live editing (Kit UI protocol 7b), without React: the session's `run` and
 * `tool` under leases, for a host that coordinates them. The SDK calls it uses are passed in
 * (`LeaseKit`), so `leaseDispatch.test.mjs` runs it against a fake host.
 *
 * - A command, a key and a press take the leases the engine plans for them
 *   (`collaborationScopes`, `bindings/wasm/src/live.rs`: from what the trial run would write).
 *   When the plan cannot be made (the planning copy fails, or the edit writes what no lease
 *   names), the edit is refused with a notice, never run unleased (L4).
 * - A press holds its leases until the release, which writes; vector edit mode, a rename box and a
 *   value scrub hold theirs until they end. Before any of them writes, the leases are reconfirmed:
 *   one that expired while the connection was down and is held by someone else now, or a host that
 *   cannot be reached, drops the edit (a drag as Escape drops it, a scrub is cancelled), writes
 *   nothing and tells the person (L2). A command run while such a lease is held asks again too.
 */
import type { HostConnection, KitEngine, KitLeases, KitSession, LeaseOptions, LeaseOutcome } from '@kition/sdk/editor'

type Params = Record<string, unknown>
type Scope = { type: 'page' | 'object'; page: string; id?: string }
type Granted = Extract<LeaseOutcome, { granted: true }>
type Refusal = Extract<LeaseOutcome, { granted: false }>
type Strings = (key: string, values?: Record<string, string | number>) => string

/** What of the SDK the dispatch uses. */
export type LeaseKit = {
  kitLeases: (host: HostConnection) => KitLeases
  withObjectLease: (host: HostConnection, scope: string | null, edit: () => void | Promise<void>, options?: LeaseOptions) => Promise<LeaseOutcome>
  colourOf: (principalId: string, color?: string) => string
}

/** Whether two scopes collide as a page-class host decides it: a page and what is on it, two objects by id. */
export function collides(a: string, b: string) {
  if (a === b || a === '*' || b === '*') return true
  if (!a.startsWith('{') || !b.startsWith('{')) return false
  const left: Scope = JSON.parse(a)
  const right: Scope = JSON.parse(b)
  return left.type === 'object' && right.type === 'object' ? left.id === right.id : left.page === right.page
}

/** Several scopes travel as one JSON array. */
export const parts = (scope: string): string[] => (scope.startsWith('[') ? JSON.parse(scope) : [scope])

/** The scopes an edit takes, as the engine plans them (null: none). Throws when it cannot plan. */
export async function scopeFor(doc: Pick<KitEngine, 'invoke'>, request: Params): Promise<string | null> {
  const scopes: string[] = JSON.parse(await doc.invoke<string>('collaborationScopes', JSON.stringify(request)))
  return scopes.length > 1 ? JSON.stringify(scopes) : (scopes[0] ?? null)
}

/**
 * The SDK asks for one scope at a time; an edit of several objects asks for all of them, each
 * checked against the others' leases with the page-class rule, and gives back the ones it got when
 * one is refused. Grants are counted, so an edit inside a gesture that holds a scope shares it; a
 * counted grant is reconfirmed before it is used again (the lease may have expired meanwhile).
 * `reconfirm` goes through the same queue but never answers from the counted grants: it asks the
 * host's list, and the host again when the list no longer has the lease. Both call the host's own
 * `acquire`, not the queued one, so neither waits on itself.
 */
export function installLeases(store: KitLeases) {
  const { acquire, release, reconfirm } = store
  const held = new Map<string, { count: number; grant: Granted }>()
  let tail = Promise.resolve()
  const order = <T,>(work: () => Promise<T>) => {
    const step = tail.then(work)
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
  const other = (key: string) => store.list().find((item) => !item.holder.self && collides(key, item.scope))
  const confirm = async (key: string, options?: number | LeaseOptions): Promise<LeaseOutcome> => {
    const mine = store.list().find((item) => item.holder.self && item.scope === key)
    if (mine) return { granted: true, lease: mine }
    const holder = other(key)
    if (holder) return { granted: false, reason: 'held', holder: holder.holder }
    return acquire(key, options)
  }
  store.acquire = (scope, options) => order(async () => {
    if (!scope) return acquire(scope, options)
    const granted: string[] = []
    let result: LeaseOutcome = { granted: true, lease: null }
    try {
      for (const key of parts(scope)) {
        const holder = other(key)
        const mine = held.get(key)
        result = holder ? { granted: false, reason: 'held', holder: holder.holder } : mine ? await confirm(key, options) : await acquire(key, options)
        if (!result.granted) {
          await drop(granted)
          return result
        }
        if (mine) {
          mine.count++
          mine.grant = result
        } else if (result.lease) held.set(key, { count: 1, grant: result })
        granted.push(key)
      }
      return result
    } catch (error) {
      await drop(granted)
      throw error
    }
  })
  store.release = (scope) => order(() => drop(parts(scope)))
  store.reconfirm = (scope, options) => order(async () => {
    let result: LeaseOutcome = { granted: true, lease: null }
    for (const key of parts(scope)) {
      result = await confirm(key, options)
      if (!result.granted) return result
      const counted = held.get(key)
      if (counted) counted.grant = result
    }
    return result
  })
  return () => {
    store.acquire = acquire
    store.release = release
    store.reconfirm = reconfirm
    void order(() => Promise.all([...held.keys()].map((key) => release(key))))
  }
}

/** One edit's leases, held from its start until `end`. */
export class HeldEdit {
  private endEdit = () => {}
  private finished: Promise<unknown> = Promise.resolve()
  private scope: string | null = null

  async start(kit: LeaseKit, host: HostConnection, scope: string | null): Promise<boolean> {
    await this.end()
    if (!scope) return true
    let ready!: (granted: boolean) => void
    const granted = new Promise<boolean>((resolve) => { ready = resolve })
    const duration = new Promise<void>((resolve) => { this.endEdit = resolve })
    this.finished = kit.withObjectLease(host, scope, async () => {
      this.scope = scope
      ready(true)
      await duration
    }).then((outcome) => { if (!outcome.granted) ready(false) }, () => ready(false))
    return granted
  }

  /** Whether the session still holds this edit's leases; the refusal otherwise. */
  async confirm(kit: LeaseKit, host: HostConnection): Promise<Refusal | null> {
    if (!this.scope) return null
    const outcome = await kit.kitLeases(host).reconfirm(this.scope)
    return outcome.granted ? null : outcome
  }

  end() {
    this.scope = null
    this.endEdit()
    return this.finished
  }
}

/** A pointer gesture's leases: what the press takes, and what its later samples need besides. */
export class GestureLeases {
  private keys = new Set<string>()
  private edits: HeldEdit[] = []

  async extend(kit: LeaseKit, host: HostConnection, scope: string | null) {
    const extra = scope ? parts(scope).filter((key) => !this.keys.has(key)) : []
    if (!extra.length) return true
    const edit = new HeldEdit()
    if (!(await edit.start(kit, host, JSON.stringify(extra)))) return false
    extra.forEach((key) => this.keys.add(key))
    this.edits.push(edit)
    return true
  }

  /** Whether the session still holds every lease the gesture took; the first refusal otherwise. */
  async confirm(kit: LeaseKit, host: HostConnection): Promise<Refusal | null> {
    if (!this.keys.size) return null
    const outcome = await kit.kitLeases(host).reconfirm(JSON.stringify([...this.keys]))
    return outcome.granted ? null : outcome
  }

  async end() {
    this.keys.clear()
    await Promise.all(this.edits.splice(0).map((edit) => edit.end()))
  }
}

/** One document's long-held leases: a pointer gesture, vector edit mode and a value scrub. */
export const leaseHolds = () => ({ pointer: new GestureLeases(), vector: new HeldEdit(), scrub: new HeldEdit(), refused: false })
export type LeaseHolds = ReturnType<typeof leaseHolds>

const comments: LeaseOptions = { permission: 'comment' }
/** Keys that edit the selected layers (or, in vector edit mode, the selected points). */
const EDIT_KEYS = /^(Backspace|Delete|Enter|Arrow(Up|Down|Left|Right))$/

/** Tells the person why an edit was not made: who holds what it changes, or that nobody can be reached. */
export function tellRefusal(host: HostConnection, kit: LeaseKit, t: Strings, refusal: Refusal) {
  if (refusal.reason === 'held') {
    const { holder } = refusal
    const title = holder ? t('lease.held', { name: holder.name }) : t('lease.heldSomeone')
    const coloured = holder && (holder.color || host.init.capabilities.includes('notice-color'))
    host.notify(coloured ? { level: 'info', title, color: kit.colourOf(holder.principalId, holder.color) } : { level: 'info', title })
  } else if (refusal.reason === 'unavailable') {
    host.notify({ level: 'warning', title: t('lease.unreachable') })
  }
}

/**
 * The session's `run` and `tool` with leases around the person's edits (commands, the engine
 * tools' presses, releases and keys), and the scrub's begin, confirm and end.
 * `editing` answers what the engine edits now (`none`, `text`, `vector`…).
 */
export function leaseDispatch<T>(
  host: HostConnection,
  session: Pick<KitSession<T>, 'run' | 'tool'> & { doc: Pick<KitEngine, 'invoke'> },
  editing: () => string | undefined,
  holds: LeaseHolds,
  t: Strings,
  kit: LeaseKit,
) {
  const { doc, run: send, tool: input } = session
  // L4: an edit whose leases cannot be planned is refused, with a notice.
  const plan = (request: Params) => scopeFor(doc, request).then(
    (scope) => ({ ok: true as const, scope }),
    () => {
      host.notify({ level: 'warning', title: t('lease.planFailed') })
      return { ok: false as const, scope: null }
    },
  )
  /** L2: a lease held since earlier is still this session's; tells the person when it is not. */
  const still = async (edit: HeldEdit | GestureLeases) => {
    const lost = await edit.confirm(kit, host)
    if (lost) tellRefusal(host, kit, t, lost)
    return !lost
  }
  const run: KitSession<T>['run'] = async (command, params = {}, ...rest) => {
    const planned = await plan({ command, params })
    if (!planned.ok) return null
    if (!planned.scope) return send(command, params, ...rest)
    if (command === 'vector.edit.begin') {
      return (await holds.vector.start(kit, host, planned.scope)) ? send(command, params, ...rest) : null
    }
    let answer: Awaited<ReturnType<KitSession<T>['run']>> = null
    await kit.withObjectLease(host, planned.scope, async () => { answer = await send(command, params, ...rest) }, command.startsWith('comment.') ? comments : undefined)
    return answer
  }
  const tool: KitSession<T>['tool'] = async <R,>(name: Parameters<KitSession<T>['tool']>[0], args: unknown[] = [], settled = false) => {
    const perform = () => input<R>(name, args, settled)
    if (name === 'pointer') {
      const pointer = JSON.parse(String(args[0]))
      const escape = () => input<R>('toolKey', ['Escape', '{}', pointer.zoom], true)
      if (pointer.action === 'down') {
        await holds.pointer.end()
        const planned = await plan({ pointer })
        holds.refused = !planned.ok || !(await holds.pointer.extend(kit, host, planned.scope))
        return holds.refused ? null : perform()
      }
      if (pointer.action === 'doubleClick') {
        const planned = await plan({ pointer })
        if (!planned.ok) return null
        if (planned.scope && !(await holds.vector.start(kit, host, planned.scope))) return null
      }
      if (pointer.action === 'drag' || pointer.action === 'up') {
        try {
          if (holds.refused) return null
          const planned = await plan({ pointer })
          if (!planned.ok) {
            holds.refused = true
            return await escape()
          }
          // The release writes: the leases the press took must still be this session's (L2).
          if (pointer.action === 'up' && !(await still(holds.pointer))) {
            holds.refused = true
            return await escape()
          }
          if (!(await holds.pointer.extend(kit, host, planned.scope))) {
            holds.refused = true
            return await escape()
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
        try { return await perform() } finally {
          await holds.pointer.end()
          holds.refused = false
        }
      }
      const now = editing()
      // In vector edit mode the mode's lease covers the keys; it is reconfirmed before one writes.
      if (now === 'vector' && EDIT_KEYS.test(key) && key !== 'Enter') {
        return (await still(holds.vector)) ? perform() : null
      }
      if (now === 'none' && EDIT_KEYS.test(key)) {
        const planned = await plan({ key, mods: args[1] ?? '{}' })
        if (!planned.ok) return null
        if (key === 'Enter' && planned.scope) {
          if (!(await holds.vector.start(kit, host, planned.scope))) return null
          try { return await perform() } finally {
            if (editing() !== 'vector') await holds.vector.end()
          }
        }
        if (planned.scope) {
          let result: R | null = null
          await kit.withObjectLease(host, planned.scope, async () => { result = await perform() })
          return result
        }
      }
    }
    return perform()
  }
  const scrub = {
    begin: async () => {
      const planned = await plan({})
      return planned.ok && holds.scrub.start(kit, host, planned.scope)
    },
    /** Before the scrub commits: whether its leases are still this session's (L2). */
    confirm: () => still(holds.scrub),
    end: () => holds.scrub.end(),
  }
  return { run, tool, scrub }
}
