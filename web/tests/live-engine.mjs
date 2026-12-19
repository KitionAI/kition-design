import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import test from 'node:test'
import init, { DesignDocument } from '../public/engine/kition_design_kit.js'

await init({ module_or_path: await readFile(new URL('../public/engine/kition_design_kit_bg.wasm', import.meta.url)) })
const name = 'Shared.kdesign'
const empty = new Uint8Array()
const run = (doc, command, params = {}) => JSON.parse(doc.execute(command, JSON.stringify(params)))
const query = (doc, request, params = {}) => JSON.parse(doc.query(request, JSON.stringify(params)))
const node = (doc, id) => query(doc, 'node', { id })
const sameBytes = (a, b, why) => assert(Buffer.from(a).equals(Buffer.from(b)), why)
const checkpoint = doc => [doc.save(name), doc.snapshot(), doc.blobs()]

function room(t) {
  const first = DesignDocument.create(name, 640, 480)
  const docs = [first]
  t.after(() => docs.forEach(doc => doc.free()))
  const rect = x => run(first, 'shape.rectangle', { x, y: 100, width: 40, height: 40 }).id
  const a = rect(20), b = rect(140), c = rect(250)
  const text = run(first, 'text.add', { text: 'ab', x: 20, y: 200 }).id
  let seq = 0n
  first.startLive(seq)
  const join = (pair = checkpoint(first)) => {
    const doc = DesignDocument.openWithKdmState(name, ...pair)
    docs.push(doc)
    sameBytes(doc.version(), first.version(), 'joining preserves the saved version')
    sameBytes(doc.snapshot(), first.snapshot(), 'joining preserves the entire snapshot')
    assert.deepEqual(JSON.parse(new TextDecoder().decode(doc.exportChanges(first.version()))).changes, [])
    doc.startLive(seq)
    assert.equal(doc.exportLive().length, 0, 'opening a matching checkpoint has nothing to submit')
    return doc
  }
  const submit = writer => {
    const batch = writer.exportLive()
    assert(batch.length, 'a local edit exports an ordered batch')
    seq++
    for (const reader of docs.filter(doc => doc !== writer)) {
      reader.addBlobs(writer.blobs())
      reader.receiveLive(seq, batch)
    }
    writer.acceptLive(seq, batch)
  }
  return { first, join, docs, submit, a, b, c, text }
}

test('two writers keep distinct edits and a multi-layer Undo belongs to the author', t => {
  const { first, join, submit, docs, a, b, c } = room(t)
  const second = join()
  const history = DesignDocument.openWithKdmState(name, ...checkpoint(first))
  t.after(() => history.free())
  const names = [a, b].map(id => node(first, id).name)
  run(first, 'object.rename', { ids: [a, b], name: 'Pair' })
  run(second, 'object.rename', { ids: [c], name: 'Other' })
  const touched = JSON.parse(history.touchedObjects([first.exportLive()]))
  assert(new Set(touched[0]).size >= 2, 'history names both changed objects')
  submit(first)
  submit(second)
  for (const doc of docs) {
    for (const id of [a, b]) assert.match(node(doc, id).name, /Pair/)
    assert.equal(node(doc, c).name, 'Other')
  }
  assert(JSON.parse(first.undo()).done)
  submit(first)
  for (const doc of docs) {
    assert.deepEqual([a, b].map(id => node(doc, id).name), names)
    assert.equal(node(doc, c).name, 'Other')
  }
  sameBytes(first.snapshot(), second.snapshot(), 'all acknowledged edits converge')
})

test('two insertions in one text frame survive and only the author takes theirs back', t => {
  const { first, join, submit, docs, text } = room(t)
  const second = join()
  for (const [doc, chars] of [[first, '猫'], [second, '🌱']]) {
    run(doc, 'text.edit.begin', { id: text, caret: 1 })
    doc.toolText(chars, 1)
    run(doc, 'text.edit.end')
  }
  submit(first)
  submit(second)
  for (const doc of docs) assert.equal(node(doc, text).characters, 'a猫🌱b')
  assert(JSON.parse(second.undo()).done)
  submit(second)
  for (const doc of docs) assert.equal(node(doc, text).characters, 'a猫b')
})

test('remote removal clears selected layers and discards the composition on a removed text frame', t => {
  const { first, join, submit, a, text } = room(t)
  const second = join()
  run(first, 'select.set', { ids: [a] })
  run(second, 'edit.delete', { ids: [a] })
  submit(second)
  assert(!JSON.parse(first.inspect()).selection.includes(a))
  run(first, 'text.edit.begin', { id: text, caret: 1 })
  first.toolPreedit('ni', 2, 1)
  run(second, 'edit.delete', { ids: [text] })
  submit(second)
  assert.equal(JSON.parse(first.inspect()).editing, 'none')
  assert.equal(query(first, 'textCaret'), null)
  assert.equal(first.exportLive().length, 0)
})

test('three writers converge through concurrent commands, late join and cold reopen', t => {
  const { first, join, submit, docs, a, b, c } = room(t)
  const second = join()
  run(second, 'object.rename', { ids: [b], name: 'before checkpoint' })
  submit(second)
  const late = join()
  run(late, 'object.rename', { ids: [c], name: 'joined' })
  submit(late)
  let random = 0x54f3ce1
  const next = n => {
    random = (Math.imul(random, 1664525) + 1013904223) >>> 0
    return Math.floor(random / 4294967296 * n)
  }
  for (let round = 0; round < 40; round++) {
    for (const [i, doc] of docs.entries()) {
      const ids = [[a, b, c][i]]
      switch (next(3)) {
        case 0: run(doc, 'object.rename', { ids, name: 'edit-' + round + '-' + i }); break
        case 1: run(doc, 'transform.move', { ids, dx: next(7) + 1, dy: next(7) }); break
        case 2: run(doc, 'node.set', { ids, props: { opacity: (1 + round * 3 + i) / 128 } }); break
      }
    }
    const start = next(3)
    for (let i = 0; i < 3; i++) submit(docs[(start + i) % 3])
  }
  for (const doc of docs) {
    sameBytes(doc.snapshot(), first.snapshot(), 'all three online snapshots match')
    sameBytes(doc.version(), first.version(), 'agreed version')
    assert.equal(doc.exportLive().length, 0)
  }
  const pair = checkpoint(first)
  const cold = join(pair)
  sameBytes(cold.exportChanges(empty), first.exportChanges(empty), 'full cold KDM state export')
  sameBytes(cold.save(name), pair[0], 'cold saved file')
  sameBytes(cold.blobs(), pair[2], 'cold blobs')
})

test('committed typing is shared while both in-place editors stay open', t => {
  const { first, join, submit, text } = room(t)
  const second = join()
  for (const doc of [first, second]) run(doc, 'text.edit.begin', { id: text, caret: 1 })
  first.toolText('左', 1)
  second.toolPreedit('ni', 2, 1)
  const saved = second.editorState()
  submit(first)
  second.restoreEditorState(saved)
  assert.equal(node(second, text).characters, 'a左b')
  assert.equal(query(second, 'textSelection').caret, 2, 'caret follows the agreed insertion')
  assert.equal(query(second, 'textSelection').preedit.text, 'ni')
  second.toolText('你', 1)
  submit(second)
  assert.equal(node(first, text).characters, 'a左你b')
  assert.equal(JSON.parse(first.inspect()).editing, 'text')
  for (const doc of [first, second]) run(doc, 'text.edit.end')
  assert.equal(first.exportLive().length, 0)
  assert.equal(second.exportLive().length, 0)
})

test('independent engines plan conflicting leases for the same layer, its order and its ancestors', t => {
  const { first, join, submit, a, b } = room(t)
  const second = join()
  const scopes = (doc, command, params) => JSON.parse(doc.collaborationScopes(JSON.stringify({ command, params }))).map(s => JSON.parse(s))
  const style = (doc, id) => scopes(doc, 'node.set', { ids: [id], props: { opacity: 0.42 } })
  const overlaps = (left, right) => left.some(l => right.some(r =>
    l.type === 'object' && r.type === 'object' ? l.id === r.id : l.page === r.page))
  const held = style(first, a)
  assert(overlaps(held, style(second, a)))
  assert(!overlaps(held, style(second, b)))
  assert(overlaps(held, scopes(second, 'arrange.bringToFront', { ids: [a] })))
  assert(overlaps(held, scopes(second, 'edit.delete', { ids: [a] })))
  const frame = run(first, 'frame.add', { x: 20, y: 20, width: 200, height: 100 }).id
  submit(first)
  const container = style(first, frame)
  const add = { parent: frame, x: 35, y: 35, width: 12, height: 18 }
  assert.deepEqual(scopes(second, 'shape.rectangle', add), [])
  const child = run(second, 'shape.rectangle', add).id
  assert(overlaps(container, style(second, child)), 'an existing container grant covers a newly created child')
  submit(second)
  assert(overlaps(style(second, child), style(first, frame)), 'a held child excludes a container edit')
})

test('replacing a text layer\'s characters takes no lease and keeps both people\'s characters', t => {
  const { first, join, submit, docs, text } = room(t)
  const second = join()
  const scopes = (doc, command, params) => JSON.parse(doc.collaborationScopes(JSON.stringify({ command, params }))).map(s => JSON.parse(s))
  const overlaps = (left, right) => left.some(l => right.some(r =>
    l.type === 'object' && r.type === 'object' ? l.id === r.id : l.page === r.page))
  const converged = why => {
    for (const doc of docs) {
      sameBytes(doc.snapshot(), first.snapshot(), why + ': snapshots match')
      sameBytes(doc.version(), first.version(), why + ': versions match')
      assert.equal(doc.exportLive().length, 0)
    }
  }
  for (const doc of docs) {
    assert.deepEqual(scopes(doc, 'text.set', { id: text, characters: 'Xab' }), [], 'text.set asks for no lease')
    assert.deepEqual(scopes(doc, 'text.set', { ids: [text], characters: 'abY' }), [])
    assert.deepEqual(scopes(doc, 'node.set', { ids: [text], props: { characters: 'abZ' } }), [], 'setting only the characters asks for no lease')
    assert.deepEqual(scopes(doc, 'edit.replace', { text: 'b', replacement: 'c', all: true }), [], 'replacing text in text layers asks for no lease')
  }
  // Different positions.
  run(first, 'text.set', { id: text, characters: 'Xab' })
  run(second, 'text.set', { id: text, characters: 'abY' })
  submit(first)
  submit(second)
  for (const doc of docs) assert.equal(node(doc, text).characters, 'XabY')
  converged('different positions')
  // The same position.
  run(first, 'text.set', { id: text, characters: 'Xa猫bY' })
  run(second, 'text.set', { id: text, characters: 'Xa🌱bY' })
  submit(second)
  submit(first)
  const merged = node(first, text).characters
  assert.match(merged, /^Xa(猫🌱|🌱猫)bY$/, 'both insertions at one position are kept: ' + merged)
  for (const doc of docs) assert.equal(node(doc, text).characters, merged)
  converged('same position')
  // A property of the layer stays leased: a held restyle excludes the other's restyle and
  // rename, never the other's typing.
  const held = scopes(first, 'node.set', { ids: [text], props: { opacity: 0.5 } })
  assert(held.length, 'restyling the text layer asks for its lease')
  assert(overlaps(held, scopes(second, 'node.set', { ids: [text], props: { opacity: 0.25 } })))
  assert(overlaps(held, scopes(second, 'object.rename', { ids: [text], name: 'Title' })))
  assert(overlaps(held, scopes(second, 'edit.delete', { ids: [text] })))
  assert(overlaps(held, scopes(second, 'node.set', { ids: [text], props: { characters: 'Q', opacity: 0.25 } })), 'characters with a property still lease')
  assert.deepEqual(scopes(second, 'text.set', { id: text, characters: merged + '!' }), [])
  run(first, 'node.set', { ids: [text], props: { opacity: 0.5 } })
  run(second, 'text.set', { id: text, characters: merged + '!' })
  submit(first)
  submit(second)
  for (const doc of docs) {
    assert.equal(node(doc, text).characters, merged + '!')
    assert.equal(node(doc, text).opacity, 0.5)
  }
  converged('restyle against typing')
})

test('composing over selected text stays private until commit', t => {
  const { first, join, submit, text } = room(t)
  const second = join()
  run(first, 'text.edit.begin', { id: text })
  first.toolPreedit('ni', 2, 1)
  assert.equal(node(first, text).characters, 'ab')
  assert.equal(query(first, 'textSelection').preedit.text, 'ni')
  assert.equal(first.exportLive().length, 0)
  first.toolPreedit('', 0, 1)
  assert.equal(first.exportLive().length, 0)
  first.toolPreedit('ni', 2, 1)
  first.toolText('你', 1)
  submit(first)
  assert.equal(node(second, text).characters, '你')
  assert(JSON.parse(first.undo()).done)
  submit(first)
  assert.equal(node(second, text).characters, 'ab')
})
