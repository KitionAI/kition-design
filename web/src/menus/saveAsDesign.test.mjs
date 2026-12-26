// Save as Kition design (G5): an imported .fig or .sketch is saved as a .kdesign beside it, which
// the host then opens in this tab.
import test from 'node:test'
import assert from 'node:assert/strict'
import { designPath, isImported, saveAsDesign, saveImported } from './saveAsDesign.ts'

test('only an imported file offers the row', () => {
  assert(isImported('Designs/Kit.fig') && isImported('Old.SKETCH'))
  assert(!isImported('Plan.kdesign') && !isImported('Notes') && !isImported('a.fig.kdesign'))
})

test('the design is written beside the import and opened in this tab', async () => {
  const calls = []
  const host = {
    path: 'Designs/Kit.fig',
    write: async (path, bytes) => { calls.push(['write', path, bytes.length]); return path },
    open: async (path) => { calls.push(['open', path]) },
  }
  assert.equal(designPath('Kit.sketch'), 'Kit.kdesign')
  assert.equal(await saveAsDesign(host, new Uint8Array([80, 75])), 'Designs/Kit.kdesign')
  assert.deepEqual(calls, [['write', 'Designs/Kit.kdesign', 2], ['open', '/Designs/Kit.kdesign']])
})

// An engine's document that answers as its `version` says; each answer first runs `meanwhile`.
const NAMED = [{ asset: 'kition-asset:a', mime: 'image/png' }]
const document = ({ version = () => 1, meanwhile = () => {} } = {}) => ({
  invoke: async (method) => {
    meanwhile(method)
    const at = version()
    if (method === 'version') return new Uint8Array([at])
    if (method === 'nativeFile') return new Uint8Array([80, 75, at])
    if (method === 'assets') return JSON.stringify(at === 1 ? NAMED : [...NAMED, { asset: 'kition-asset:b', mime: 'image/png' }])
    throw new Error(`no ${method}`)
  },
})

function saving(design) {
  const calls = []
  return {
    calls,
    host: {
      path: 'Designs/Kit.fig',
      design,
      changed: 'it changed',
      keepImages: async (_doc, images) => { calls.push(['keep', images.length]) },
      write: async (path, bytes) => { calls.push(['write', path, bytes[2]]); return path },
      open: async (path) => { calls.push(['open', path]) },
    },
  }
}

// The file names its images and holds none: written before the host keeps them, it would open
// without them (regressions/issue-save-as-design-pictures).
test('the design is written only once the host keeps every image it names', async () => {
  const doc = document()
  const { host, calls } = saving(() => doc)
  let stored
  const keepImages = (of, images) => {
    assert.equal(of, doc)
    assert.deepEqual(images, NAMED)
    return new Promise((resolve) => { stored = resolve })
  }
  const written = saveImported({ ...host, keepImages })
  await new Promise((resolve) => setTimeout(resolve, 5))
  assert.deepEqual(calls, [], 'not while an image is on its way')
  stored()
  assert.equal(await written, 'Designs/Kit.kdesign')
  assert.deepEqual(calls, [['write', 'Designs/Kit.kdesign', 1], ['open', '/Designs/Kit.kdesign']])
  calls.length = 0
  await assert.rejects(saveImported({ ...host, keepImages: async () => { throw new Error('the folder is full') } }), /the folder is full/)
  assert.deepEqual(calls, [], 'an image that is not kept: no file, and the design stays open')
})

test('the file and the images kept for it are of the same version of the design', async () => {
  // Changed once, after the file was made: both are read again.
  let at = 1
  const once = document({ version: () => at, meanwhile: (method) => { if (method === 'assets') at = 2 } })
  const first = saving(() => once)
  await saveImported(first.host)
  assert.deepEqual(first.calls, [['keep', 2], ['write', 'Designs/Kit.kdesign', 2], ['open', '/Designs/Kit.kdesign']])
  // Changed at every step: refused, and nothing is sent or written.
  const always = document({ version: () => at, meanwhile: () => { at += 1 } })
  const second = saving(() => always)
  await assert.rejects(saveImported(second.host), /it changed/)
  assert.deepEqual(second.calls, [])
})

test('a design read anew meanwhile is saved as it is now, and never another one in its place', async () => {
  // The first document is closed while it is read, and no longer answers.
  let now = null
  const closing = (next) => document({ meanwhile: (method) => { if (method === 'assets') { now = next; throw new Error('closed') } } })
  now = closing(document({ version: () => 7 }))
  const anew = saving(() => now)
  await saveImported(anew.host)
  assert.deepEqual(anew.calls, [['keep', 2], ['write', 'Designs/Kit.kdesign', 7], ['open', '/Designs/Kit.kdesign']])
  now = closing(null)
  const other = saving(() => now)
  await assert.rejects(saveImported(other.host), /it changed/)
  assert.deepEqual(other.calls, [])
  // A document that is still open and fails says why.
  const broken = document({ meanwhile: () => { throw new Error('the engine stopped') } })
  await assert.rejects(saveImported(saving(() => broken).host), /the engine stopped/)
})
