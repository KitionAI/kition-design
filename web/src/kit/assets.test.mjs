// The design's images in the host's asset store (G3, the kit asset standard K1, K2, K4).
import test from 'node:test'
import assert from 'node:assert/strict'
import { DesignAssets, ImagesUnavailable, keepImage } from './assets.ts'

const PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 1, 2, 3])
const ref = (n) => `kition-asset:${String(n).repeat(64).slice(0, 64)}`

function host(keeps = true) {
  const stored = new Map()
  const puts = []
  return {
    stored,
    puts,
    store: {
      keeps: () => keeps,
      put: async (bytes, mime) => {
        puts.push(mime)
        const r = ref(bytes.length)
        stored.set(r, { bytes: bytes.slice().buffer, mime })
        return r
      },
      get: async (r) => stored.get(r) ?? null,
    },
  }
}

test('an image is kept in the host store before it is placed', async () => {
  const { store, puts } = host()
  assert.equal(await keepImage(store, PNG, 'no assets'), ref(PNG.length))
  assert.deepEqual(puts, ['image/png'])
})

test('a host that keeps no assets refuses the image with the notice', async () => {
  const { store, puts } = host(false)
  await assert.rejects(keepImage(store, PNG, 'Images need a host that keeps them'), (error) => error instanceof ImagesUnavailable && error.message === 'Images need a host that keeps them')
  assert.deepEqual(puts, [])
})

test('the design keeps its images in the host store and the engine is handed the ones it lacks', async () => {
  const { store, stored } = host()
  const given = []
  const local = new Uint8Array([9, 9, 9])
  stored.set(ref(7), { bytes: new Uint8Array([7, 7]).buffer, mime: 'image/png' })
  const engine = {
    assets: async () => [{ asset: ref(3), mime: 'image/png' }, { asset: ref(7), mime: 'image/png' }],
    bytes: async (r) => (r === ref(3) ? local : new Uint8Array()),
    wanted: async () => [ref(7)].filter((r) => !given.includes(r)),
    give: async (r) => { given.push(r); return true },
  }
  const assets = new DesignAssets(store, engine)
  assert.equal(await assets.sync(), true, 'the engine took bytes')
  assert(stored.has(ref(3)), 'the image only the engine held is kept in the host store')
  assert.deepEqual(given, [ref(7)], 'the image the engine lacked was handed over')
  assert.equal(await assets.sync(), false, 'nothing more to do')
})

// For a file that is opened from the host's store (regressions/issue-save-as-design-pictures).
const notices = { unavailable: 'no attachments here', missing: 'an image has not loaded' }
const named = (...sizes) => sizes.map((n) => ({ asset: ref(n), mime: 'image/png' }))
const holding = (...sizes) => ({
  assets: async () => named(3, 7),
  bytes: async (r) => new Uint8Array(sizes.find((n) => ref(n) === r) ?? 0),
  wanted: async () => [],
  give: async () => false,
})

test('every image a file names is kept, or the reason one is not comes back', async () => {
  const all = host()
  await new DesignAssets(all.store, holding(3, 7)).keepAll(named(3, 7), notices)
  assert.deepEqual([...all.stored.keys()], [ref(3), ref(7)])
  // One the engine lacks is the host's already, or the file would open without it.
  const some = host()
  await assert.rejects(new DesignAssets(some.store, holding(3)).keepAll(named(3, 7), notices), /an image has not loaded/)
  some.stored.set(ref(7), { bytes: new ArrayBuffer(7), mime: 'image/png' })
  await new DesignAssets(some.store, holding(3)).keepAll(named(3, 7), notices)
  // The host's own reason, and a host that keeps none.
  const full = { ...host().store, put: async () => { throw new Error('the folder is full') } }
  await assert.rejects(new DesignAssets(full, holding(3, 7)).keepAll(named(3, 7), notices), /the folder is full/)
  await assert.rejects(new DesignAssets(host(false).store, holding(3, 7)).keepAll(named(3, 7), notices), (error) => error instanceof ImagesUnavailable && error.message === 'no attachments here')
  await new DesignAssets(host(false).store, holding()).keepAll([], notices)
})

test('an image the host has is not sent again, and one on its way is waited for', async () => {
  const { store, puts } = host()
  let arrive
  const slow = { ...store, put: async (bytes, mime) => { await new Promise((resolve) => { arrive = resolve }); return store.put(bytes, mime) } }
  const assets = new DesignAssets(slow, holding(3))
  const background = assets.sync()
  await new Promise((resolve) => setTimeout(resolve, 0))
  let kept = false
  const keeping = assets.keepAll(named(3), notices).then(() => { kept = true })
  await new Promise((resolve) => setTimeout(resolve, 0))
  assert.equal(kept, false, 'not before the upload under way is done')
  arrive()
  await Promise.all([background, keeping])
  await assets.keepAll(named(3), notices)
  assert.deepEqual(puts, ['image/png'], 'sent once')
})

test('a refused upload is no reason to stop when the host has the image', async () => {
  const { store, stored } = host()
  let sent = 0
  const full = { ...store, put: async () => { sent += 1; throw new Error('the folder is full') } }
  stored.set(ref(3), { bytes: new ArrayBuffer(3), mime: 'image/png' })
  const assets = new DesignAssets(full, holding(3))
  await assets.keepAll(named(3), notices)
  await assets.keepAll(named(3), notices)
  assert.equal(sent, 1, 'and it is known to be there from then on')
})
