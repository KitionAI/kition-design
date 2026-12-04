// Live editing's lease dispatch against a fake coordinating host (G9, L2, L4).
// L2: a drag takes its leases at the press and writes at the release; vector edit mode, a rename
// box and a value scrub hold theirs until they end. Before any of them writes, its leases are
// reconfirmed, and one lost meanwhile (expired while the connection was down, held by someone else
// now, or the host unreachable) drops the edit and tells the person.
// L4: an edit whose leases the engine cannot plan is refused with a notice, never run unleased.
import test from 'node:test'
import assert from 'node:assert/strict'
import { HeldEdit, installLeases, leaseDispatch, leaseHolds } from './leaseDispatch.ts'

const ME = { principalId: 'me', name: 'Me', self: true }
const ANN = { principalId: 'ann', name: 'Ann', color: '#bd4776', self: false }
const LAYER = JSON.stringify({ type: 'object', page: 'page-1', id: 'layer-1' })
const SETTING = JSON.stringify({ type: 'object', page: 'design', id: 'settings/color_profile' })

const t = (key, values = {}) => `${key}${values.name ? ` ${values.name}` : ''}`

/** A coordinating host and the SDK's lease calls over it, as `kitLeases` and `withObjectLease` behave. */
function fakeHost() {
  const notices = []
  const state = { leases: [], reachable: true, asked: [] }
  const host = { init: { capabilities: ['lease'] }, readOnly: false, notify: (notice) => notices.push(notice) }
  const heldByOther = (scope) => state.leases.find((l) => !l.holder.self && l.scope === scope) ?? null
  const store = {
    available: true,
    list: () => state.leases,
    heldByOther,
    acquire: async (scope) => {
      state.asked.push(scope)
      if (!state.reachable) return { granted: false, reason: 'unavailable', holder: null }
      const other = heldByOther(scope)
      if (other) return { granted: false, reason: 'held', holder: other.holder }
      const lease = { scope, holder: ME }
      state.leases = [...state.leases.filter((l) => l.scope !== scope), lease]
      return { granted: true, lease }
    },
    release: async (scope) => { state.leases = state.leases.filter((l) => !(l.holder.self && l.scope === scope)) },
    reconfirm: async () => { throw new Error('the dispatch replaces reconfirm') },
  }
  const kit = {
    kitLeases: () => store,
    colourOf: (principal, color) => color ?? `colour-of-${principal}`,
    withObjectLease: async (_host, scope, edit) => {
      const known = store.heldByOther(scope)
      const outcome = known ? { granted: false, reason: 'held', holder: known.holder } : await store.acquire(scope)
      if (!outcome.granted) {
        notices.push({ level: outcome.reason === 'unavailable' ? 'warning' : 'info', title: `sdk ${outcome.reason}` })
        return outcome
      }
      try { await edit(); return outcome } finally { await store.release(scope) }
    },
  }
  const uninstall = installLeases(store)
  return { host, kit, state, notices, uninstall, store }
}

/** An engine that records what reaches it; `plan` answers `collaborationScopes` (or throws). */
function fakeSession(plan) {
  const sent = []
  const session = {
    doc: { invoke: async (_method, request) => JSON.stringify(plan(JSON.parse(request))) },
    run: async (command) => { sent.push(command); return { ran: command } },
    tool: async (name, args) => {
      sent.push(name === 'pointer' ? JSON.parse(args[0]).action : `${name} ${args[0]}`)
      return { sent: sent.at(-1) }
    },
  }
  return { session, sent }
}

const pointer = (dispatch, action) => dispatch.tool('pointer', [JSON.stringify({ action, x: 10, y: 10, zoom: 1 })])

function setup(plan = (request) => (request.pointer?.action === 'down' || request.command || request.key || !Object.keys(request).length ? [LAYER] : []), editing = 'none') {
  const fake = fakeHost()
  const { session, sent } = fakeSession(plan)
  const mode = { editing }
  const dispatch = leaseDispatch(fake.host, session, () => mode.editing, leaseHolds(), t, fake.kit)
  return { ...fake, dispatch, sent, mode }
}

/** The lease expired while the connection was down: the host's list no longer has it. */
const expire = (state) => { state.leases = state.leases.filter((l) => !l.holder.self) }

test('a drag whose lease is still held commits at the release and gives the lease back', async () => {
  const { dispatch, sent, notices, state } = setup()
  await pointer(dispatch, 'down')
  await pointer(dispatch, 'drag')
  await pointer(dispatch, 'up')
  assert.deepEqual(sent, ['down', 'drag', 'up'])
  assert.deepEqual(notices, [])
  assert.deepEqual(state.leases, [])
})

test('a drag whose lease another person took meanwhile is dropped, and the person is told who', async () => {
  const { dispatch, sent, notices, state } = setup()
  await pointer(dispatch, 'down')
  await pointer(dispatch, 'drag')
  expire(state)
  state.leases.push({ scope: LAYER, holder: ANN })
  await pointer(dispatch, 'up')
  assert.deepEqual(sent, ['down', 'drag', 'toolKey Escape'], 'the release never reaches the engine')
  assert.deepEqual(notices, [{ level: 'info', title: 'lease.held Ann', color: '#bd4776' }])
})

test('a drag whose host cannot be reached at the release is dropped with a warning', async () => {
  const { dispatch, sent, notices, state } = setup()
  await pointer(dispatch, 'down')
  expire(state)
  state.reachable = false
  await pointer(dispatch, 'up')
  assert.deepEqual(sent, ['down', 'toolKey Escape'])
  assert.deepEqual(notices, [{ level: 'warning', title: 'lease.unreachable' }])
})

test('a lease that expired but nobody took is asked for again, and the drag commits', async () => {
  const { dispatch, sent, notices, state } = setup()
  await pointer(dispatch, 'down')
  expire(state)
  const before = state.asked.length
  await pointer(dispatch, 'up')
  assert.deepEqual(sent, ['down', 'up'])
  assert.deepEqual(notices, [])
  assert(state.asked.length > before, 'the release asked the host again')
})

test('a command inside a held gesture shares its lease and reconfirms it instead of trusting the grant', async () => {
  const { dispatch, sent, state, notices } = setup()
  await pointer(dispatch, 'down')
  const answer = await Promise.race([dispatch.run('node.set', {}), new Promise((resolve) => setTimeout(() => resolve('stuck'), 500))])
  assert.deepEqual(answer, { ran: 'node.set' })
  expire(state)
  state.leases.push({ scope: LAYER, holder: ANN })
  assert.equal(await dispatch.run('node.set', {}), null, 'a lost lease refuses the next command')
  assert.deepEqual(sent, ['down', 'node.set'])
  assert.equal(notices.length, 1)
})

test('a rename box holds its lease and the rename reconfirms it before it writes', async () => {
  const { dispatch, sent, state, kit, host } = setup()
  const box = new HeldEdit()
  assert(await box.start(kit, host, LAYER))
  assert.deepEqual(await dispatch.run('object.rename', { ids: [1], name: 'A' }), { ran: 'object.rename' })
  expire(state)
  state.reachable = false
  assert.equal(await dispatch.run('object.rename', { ids: [1], name: 'B' }), null, 'the lease expired and the host cannot be reached')
  await box.end()
  assert.deepEqual(sent, ['object.rename'])
})

test('a scrub whose lease was lost is cancelled with a notice', async () => {
  const { dispatch, notices, state } = setup()
  assert.equal(await dispatch.scrub.begin(), true)
  assert.equal(await dispatch.scrub.confirm(), true, 'still held')
  expire(state)
  state.leases.push({ scope: LAYER, holder: ANN })
  assert.equal(await dispatch.scrub.confirm(), false)
  assert.deepEqual(notices, [{ level: 'info', title: 'lease.held Ann', color: '#bd4776' }])
  await dispatch.scrub.end()
})

test('a key in vector edit mode reconfirms the mode\'s lease before it writes', async () => {
  const { dispatch, sent, notices, state, mode } = setup()
  assert.deepEqual(await dispatch.run('vector.edit.begin', {}), { ran: 'vector.edit.begin' })
  mode.editing = 'vector'
  await dispatch.tool('toolKey', ['ArrowLeft', '{}', 1])
  expire(state)
  state.reachable = false
  assert.equal(await dispatch.tool('toolKey', ['ArrowLeft', '{}', 1]), null)
  assert.deepEqual(sent, ['vector.edit.begin', 'toolKey ArrowLeft'])
  assert.deepEqual(notices, [{ level: 'warning', title: 'lease.unreachable' }])
})

test('a document setting is leased like a layer: another person\'s lease refuses it', async () => {
  const { dispatch, sent, notices, state } = setup((request) => (request.command === 'file.colorProfile' ? [SETTING] : []))
  state.leases.push({ scope: SETTING, holder: ANN })
  assert.equal(await dispatch.run('file.colorProfile', { profile: 'displayP3' }), null)
  assert.deepEqual(sent, [])
  assert.equal(notices.length, 1)
})

test('an edit whose leases cannot be planned is refused with a notice (command, press, key and scrub)', async () => {
  const { dispatch, sent, notices, state } = setup(() => { throw new Error('unplanned') })
  assert.equal(await dispatch.run('variable.renameCollection', {}), null)
  await pointer(dispatch, 'down')
  await pointer(dispatch, 'drag')
  await pointer(dispatch, 'up')
  await dispatch.tool('toolKey', ['Delete', '{}', 1])
  assert.equal(await dispatch.scrub.begin(), false)
  assert.deepEqual(sent, [], 'nothing reached the engine')
  assert.equal(notices.length, 4, 'the command, the press, the key and the scrub each say so')
  assert(notices.every((notice) => notice.level === 'warning' && notice.title === 'lease.planFailed'))
  assert.deepEqual(state.asked, [])
})

test('an edit that needs no lease (a new layer) runs without asking', async () => {
  const { dispatch, sent, state } = setup(() => [])
  assert.deepEqual(await dispatch.run('shape.rectangle', {}), { ran: 'shape.rectangle' })
  assert.deepEqual(sent, ['shape.rectangle'])
  assert.deepEqual(state.asked, [])
})
