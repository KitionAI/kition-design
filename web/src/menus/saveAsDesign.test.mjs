// Save as Kition design (G5): an imported .fig or .sketch is saved as a .kdesign beside it, which
// the host then opens in this tab.
import test from 'node:test'
import assert from 'node:assert/strict'
import { designPath, isImported, saveAsDesign } from './saveAsDesign.ts'

test('only an imported file offers the row', () => {
  assert(isImported('Designs/Kit.fig') && isImported('Old.SKETCH'))
  assert(!isImported('Plan.kdesign') && !isImported('Notes') && !isImported('a.fig.kdesign'))
})

test('the design is written beside the import and opened in this tab', async () => {
  const calls = []
  const host = {
    path: 'Designs/Kit.fig',
    keepImages: async () => {},
    write: async (path, bytes) => { calls.push(['write', path, bytes.length]); return path },
    open: async (path) => { calls.push(['open', path]) },
  }
  assert.equal(designPath('Kit.sketch'), 'Kit.kdesign')
  assert.equal(await saveAsDesign(host, new Uint8Array([80, 75])), 'Designs/Kit.kdesign')
  assert.deepEqual(calls, [['write', 'Designs/Kit.kdesign', 2], ['open', '/Designs/Kit.kdesign']])
})

// The file names its images and holds none: written before the host keeps them, it would open
// without them (regressions/issue-save-as-design-pictures).
test('the design is written only once the host keeps every image it names', async () => {
  const calls = []
  const host = (keepImages) => ({
    path: 'Designs/Kit.fig',
    keepImages,
    write: async (path) => { calls.push('write'); return path },
    open: async () => { calls.push('open') },
  })
  let stored
  const saving = saveAsDesign(host(() => new Promise((resolve) => { stored = resolve })), new Uint8Array([80, 75]))
  await new Promise((resolve) => setTimeout(resolve, 5))
  assert.deepEqual(calls, [], 'not while an image is on its way')
  stored()
  await saving
  assert.deepEqual(calls, ['write', 'open'])
  calls.length = 0
  await assert.rejects(saveAsDesign(host(async () => { throw new Error('the folder is full') }), new Uint8Array([80, 75])), /the folder is full/)
  assert.deepEqual(calls, [], 'an image that is not kept: no file, and the design stays open')
})
