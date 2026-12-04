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
    write: async (path, bytes) => { calls.push(['write', path, bytes.length]); return path },
    open: async (path) => { calls.push(['open', path]) },
  }
  assert.equal(designPath('Kit.sketch'), 'Kit.kdesign')
  assert.equal(await saveAsDesign(host, new Uint8Array([80, 75])), 'Designs/Kit.kdesign')
  assert.deepEqual(calls, [['write', 'Designs/Kit.kdesign', 2], ['open', '/Designs/Kit.kdesign']])
})
