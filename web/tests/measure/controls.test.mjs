import assert from 'node:assert/strict'
import test from 'node:test'
import { capture, DesignDocument, run } from './engine.mjs'
import { pages } from './pages.mjs'
import { changedWords, lettering } from './lettering.mjs'
import { geometry } from './geometry.mjs'

test('a line break or a list broken into layers is not a change of copy', () => {
  assert.deepEqual(changedWords(['Doors open', '放假通知'], ['Doors', 'open', '放假\n通知']), [])
  assert.deepEqual(changedWords(['10:30', '三号', '三号'], ['10:31', '三号', '!']),
    ['Missing "30"', 'Missing "三"', 'Missing "号"', 'Extra "31"', 'Extra "!"'])
})

const controls = pages.filter(({ set }) => set === 'development')

test('the controls and the separate evaluation pages have distinct names', () => {
  assert.equal(new Set(pages.map(({ name }) => name)).size, pages.length)
  assert.equal(controls.length, 10)
  assert.equal(pages.filter(({ set }) => set === 'held-out').length, 10)
})

for (const { name, width, height, draw, damage } of controls) {
  test(name + ' detects ' + damage.rule + ' only after damage', () => {
    const doc = DesignDocument.create('Test.kdesign', width, height)
    try {
      draw(doc)
      const id = run(doc, 'file.inspect').pages[0].id
      const source = capture(doc, id)
      const findings = (page) => [...lettering(doc, source, page), ...geometry(source, page)]
      assert.deepEqual(findings(source), [])
      damage.apply(doc)
      const failures = findings(capture(doc, id)).filter((one) => !one.review)
      assert.ok(failures.some((one) => one.rule === damage.rule), JSON.stringify(failures))
      assert.equal(run(doc, 'edit.undo').done, true)
      assert.deepEqual(capture(doc, id).png, source.png)
    } finally {
      doc.free()
    }
  })
}
