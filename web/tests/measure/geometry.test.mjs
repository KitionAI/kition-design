import assert from 'node:assert/strict'
import test from 'node:test'
import { geometry } from './geometry.mjs'

function image(dark = () => false) {
  const data = new Uint8Array(192 * 192 * 4).fill(255)
  for (let y = 0; y < 192; y++) {
    for (let x = 0; x < 192; x++) {
      if (dark(x, y)) data[(y * 192 + x) * 4] = 0
    }
  }
  return { width: 192, height: 192, data }
}

const page = (layers) => ({ id: 'first', layers, size: { width: 600, height: 300 }, image: image() })
const box = (id, x, width, height = 50) => {
  const frame = { x, y: 0, width, height }
  return { id, name: id, kind: 'shape', parent: 'holder', frame, bounds: frame }
}

test('a full frame and a painted background do not hide gaps between siblings or at an edge', () => {
  const holder = { ...box('holder', 0, 600), parent: 'first', kind: 'frame', clip: true }
  const base = [holder, box('back', 0, 600), box('left', 0, 300)]
  const original = page([...base, box('right', 300, 300)])
  const adapted = (x, width) => page([...base, { ...box('another', x, width), source: 'right' }])
  assert.deepEqual(geometry(original, adapted(300, 299.5)), [])
  for (const copy of [adapted(315, 285), adapted(300, 285)]) {
    const [finding] = geometry(original, copy)
    assert.equal(finding.rule, 'across')
    assert.match(finding.detail, /15 pt gap/)
  }
})

test('a band may turn, but a background must continue to fill both ways', () => {
  const column = page([box('ink', 0, 35, 300)])
  assert.deepEqual(geometry(page([box('ink', 0, 600)]), column), [])
  assert.equal(geometry(page([box('ink', 0, 600, 300)]), column)[0].rule, 'across')
})

test('compare marked corners with the original and leave existing empty space alone', () => {
  const sparse = page([])
  const marked = { ...sparse, image: image((x, y) => x < 64 && y < 64 && x % 2 === 0) }
  assert.deepEqual(geometry(sparse, marked), [])
  assert.deepEqual(geometry(marked, marked), [])
  const [loss] = geometry(marked, sparse)
  assert.equal(loss.rule, 'balance')
  assert.match(loss.detail, /top left/)
  assert.doesNotMatch(loss.detail, /bottom|right/)
})

test('a flattened circle fails, while an image changing its crop only needs review', () => {
  const disc = { ...box('disc', 100, 50), geometry: { preset: 'ellipse' } }
  const photo = { ...box('photo', 200, 75), kind: 'image' }
  const original = page([disc, photo])
  const wider = [disc, photo].map((layer) => ({ ...layer, frame: { ...layer.frame, width: 100 } }))
  const [failure, warning] = geometry(original, page(wider))
  assert.equal(failure.rule, 'shape')
  assert.ok(!failure.review)
  assert.equal(warning.rule, 'shape')
  assert.ok(warning.review)
})
