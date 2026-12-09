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
