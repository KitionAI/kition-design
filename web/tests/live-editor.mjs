import assert from 'node:assert/strict'
import { mkdir } from 'node:fs/promises'
import { openHand } from './hand/harness.mjs'

const which = process.argv[2] ?? 'chromium'
const h = await openHand('live-editor', which, {
  search: 'locale=en-US&kdm-state=1&presence=1&leases=1&live=1',
  init: () => {
    const post = MessagePort.prototype.postMessage
    window.sent = []
    MessagePort.prototype.postMessage = function (message, ...rest) {
      if (['kdmState/changed', 'host/leaseAcquire', 'host/leaseRelease', 'host/notify'].includes(message?.method)) {
        window.sent.push([message.method, message.params])
      }
      return post.call(this, message, ...rest)
    }
  },
})
const { page, kit, designKit, run, node, viewAt, toPage, until } = h
const peer = { principal: 'ada', name: 'Ada', color: '#bd4776' }
const setPeers = (presence, scope) => page.evaluate(({ peer, presence, scope }) => {
  window.devHost.setPeers(presence ? [{ ...peer, selection: [], ...presence }] : [],
    scope ? [{ scope, holder: { principalId: peer.principal, name: peer.name, color: peer.color, self: false } }] : [])
}, { peer, presence, scope })
const output = id => designKit(async id => {
  const kit = window.designKit
  const buffers = await Promise.all([
    kit.invoke('exportNode', String(id), 'svg', 1), kit.invoke('exportNode', String(id), 'pdf', 1), kit.invoke('thumbnail'),
    kit.invoke('exportNodeWith', String(id), JSON.stringify({ format: 'pdf', setting: { print: { bleed: 3, cropMarks: true, bleedMarks: true, cmyk: true } } })),
  ])
  return Promise.all(buffers.map(async bytes => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)))))
}, id)

async function picture(scheme, kind) {
  const mark = kit.locator('[data-mark="' + kind + '"]').first()
  await mark.waitFor({ state: 'visible' })
  const target = kind === 'caret' ? mark.locator('.kui-collaborator-flag') : mark
  if (kind === 'caret') assert.equal(await target.textContent(), peer.name)
  const path = 'test-results/live-editor/' + which + '-' + scheme + '-' + kind + '.png'
  const png = await target.screenshot({ path })
  const count = await page.evaluate(async base64 => {
    const img = new Image()
    img.src = 'data:image/png;base64,' + base64
    await img.decode()
    const canvas = document.createElement('canvas')
    canvas.width = img.width
    canvas.height = img.height
    const ctx = canvas.getContext('2d')
    ctx.drawImage(img, 0, 0)
    const data = ctx.getImageData(0, 0, img.width, img.height).data
    let matches = 0
    for (let i = 0; i < data.length; i += 4) if (data[i] === 189 && data[i + 1] === 71 && data[i + 2] === 118) matches++
    return matches
  }, png.toString('base64'))
  assert(count >= 4, scheme + ' ' + kind + ' painted the assigned colour')
}

try {
  assert(await page.evaluate(() => Boolean(window.devHost.connection().live)), 'Design negotiates ordered co-editing')
  const frame = (await run('frame.add', { x: 6000, y: 4000, width: 260, height: 180 })).id
  const shape = (await run('shape.rectangle', { parent: frame, x: 20, y: 30, width: 80, height: 60 })).id
  const other = (await run('shape.rectangle', { x: 6300, y: 4100, width: 60, height: 60 })).id
  const label = (await run('text.add', { text: 'Shared text', x: 6100, y: 3930 })).id
  await viewAt(1, 6140, 4040)
  await run('select.set', { ids: [shape] })
  const durable = async id => designKit(async id => {
    const snapshot = JSON.parse(new TextDecoder().decode(await window.designKit.invoke('snapshot')))
    // The object model keys a layer by its id (`shape:<n>`), the engine's number with its prefix.
    return Object.keys(snapshot.objects).find(key => String(snapshot.objects[key]?.key) === 'shape:' + id)
  }, id)
  const object = await durable(shape)
  assert(object, 'the layer has a durable ID')
  assert(await until(() => page.evaluate(obj => window.devHost.presences.at(-1)?.selection.includes(obj), object)), 'selection is shared by durable id')
  await run('node.set', { ids: [shape], props: { opacity: 0.75 } })
  const scope = await designKit(obj => window.sent.filter(([method]) => method === 'host/leaseAcquire').map(([, p]) => p.scope).findLast(s => JSON.parse(s).id === obj && !JSON.parse(s).page.startsWith('tree:')), object)
  assert(scope, 'restyling leases this object')
  await run('text.edit.begin', { id: label, caret: 2 })
  const textObject = await durable(label)
  assert(await until(() => page.evaluate(obj => window.devHost.presences.at(-1)?.caret?.object === obj, textObject)), 'typing shares its caret')
  const caret = await page.evaluate(() => window.devHost.presences.at(-1).caret)
  await run('text.edit.end')
  const cleanOutput = await output(shape)
  await mkdir('test-results/live-editor', { recursive: true })
  for (const theme of ['light', 'dark']) {
    await page.evaluate(theme => window.devHost.setScheme(theme), theme)
    for (const kind of ['selection', 'caret', 'lease']) {
      await setPeers(kind === 'selection' ? { selection: [object] } : kind === 'caret' ? { caret } : {}, kind === 'lease' ? scope : null)
      await picture(theme, kind)
    }
  }
  assert.deepEqual(await output(shape), cleanOutput, 'SVG, PDF and thumbnail match with a collaborator')
  await h.part('print media hides peer marks', async () => {
    await page.emulateMedia({ media: 'print' })
    assert(await kit.locator('[data-mark="lease"]').first().isHidden())
  })
  await page.emulateMedia({ media: 'screen' })
  const point = await toPage(6050, 4060)
  await h.part('refused edits have no side effects', async () => {
    const before = await designKit(async () => Array.from(await window.designKit.invoke('version')))
    const history = await h.undoStack()
    await run('select.set', { ids: [shape] })
    await page.mouse.move(point.x, point.y)
    await page.mouse.down()
    await page.mouse.move(point.x + 35, point.y + 12, { steps: 4 })
    await page.mouse.up()
    for (const [command, params] of [
      ['node.set', { ids: [shape, other], props: { opacity: 0.31 } }],
      ['arrange.bringToFront', { ids: [shape] }],
      ['edit.delete', { ids: [shape] }],
      ['transform.move', { ids: [frame], dx: 17, dy: 6 }],
    ]) {
      await designKit(() => { window.sent.length = 0 })
      await run(command, params)
      assert(await until(() => designKit(() => window.sent.some(([m, p]) => m === 'host/notify' && p.title.includes('Ada') && p.color === '#bd4776'))), command + ' names the holder in their colour')
    }
    assert.deepEqual(await designKit(async () => Array.from(await window.designKit.invoke('version'))), before, 'refusal changes nothing')
    assert.deepEqual(await h.undoStack(), history)
    assert(!(await h.inspect()).gesture)
  })
  await setPeers(null, null)
  // Clone the agreed document in a second Wasm engine; deliver its changes through the host connection.
  await page.evaluate(async () => {
    const conn = window.devHost.connection()
    const batch = await conn.live.export()
    await conn.live.accept(1, batch.changes)
    const mod = await import('/engine/kition_design_kit.js')
    await mod.default()
    await conn.save()
    const path = [...window.devHost.files.keys()].find(p => p.endsWith('Sample.kdesign'))
    const full = window.devHost.history.kdmState(path)
    const peer = mod.DesignDocument.openWithKdmState('Shared.kdesign', new Uint8Array(), new Uint8Array(full.snapshot), new Uint8Array(full.blobs))
    peer.startLive(1n)
    let seq = 1
    window.remoteEdit = async (id, value) => {
      peer.execute(value == null ? 'edit.delete' : 'object.rename', JSON.stringify(value == null ? { ids: [id] } : { ids: [id], name: value }))
      const changes = peer.exportLive()
      await conn.live.receive(++seq, changes.buffer, peer.blobs().buffer)
      peer.acceptLive(BigInt(seq), changes)
    }
    window.remoteType = async (id, suffix) => {
      const characters = JSON.parse(peer.query('node', JSON.stringify({ id }))).characters + suffix
      peer.execute('text.set', JSON.stringify({ id, characters }))
      const changes = peer.exportLive()
      await conn.live.receive(++seq, changes.buffer, peer.blobs().buffer)
      peer.acceptLive(BigInt(seq), changes)
    }
  })
  await h.part('remote edit during a drag', async () => {
    await run('select.set', { ids: [shape] })
    await page.mouse.move(point.x, point.y)
    await page.mouse.down()
    await page.mouse.move(point.x + 18, point.y + 7, { steps: 4 })
    assert(await until(() => designKit(() => window.designKit.editor.session.state.gesture)), 'drag started')
    await page.evaluate(id => window.remoteEdit(id, 'during drag'), other)
    assert(await designKit(() => window.designKit.editor.session.state.gesture), 'remote edit leaves drag active')
    await page.mouse.move(point.x + 45, point.y + 14)
    await page.mouse.up()
    assert.equal((await node(other)).name, 'during drag')
  })
  await h.part('composition focus and view', async () => {
    await run('text.edit.begin', { id: label, caret: 3 })
    const sink = kit.locator('textarea.kui-text-sink')
    await sink.focus()
    await sink.evaluate(field => {
      for (const [type, data] of [['compositionstart', ''], ['compositionupdate', 'ni']]) {
        field.dispatchEvent(new CompositionEvent(type, { data, bubbles: true }))
      }
    })
    assert(await until(async () => (await h.query('textSelection')).preedit?.text === 'ni'))
    const selection = await h.query('textSelection'), view = await h.view()
    await page.evaluate(id => window.remoteEdit(id, 'during composition'), other)
    assert.deepEqual(await h.query('textSelection'), selection)
    assert.deepEqual(await h.view(), view)
    assert(await sink.evaluate(el => el === document.activeElement))
    await sink.evaluate(field => field.dispatchEvent(new CompositionEvent('compositionend', { data: '你', bubbles: true })))
    await page.keyboard.press('Escape')
  })
  await h.part('typing in a text layer whose properties another holds', async () => {
    const held = JSON.stringify({ ...JSON.parse(scope), id: textObject })
    await setPeers({ selection: [textObject] }, held)
    await designKit(() => { window.sent.length = 0 })
    const refusals = () => designKit(() => window.sent.filter(([m, p]) => m === 'host/notify' && p.title.includes('Ada')).length)
    const textLeases = () => designKit(obj => window.sent.filter(([m, p]) => m === 'host/leaseAcquire' && JSON.parse(p.scope).id === obj).length, textObject)
    const start = (await node(label)).characters
    const at = await toPage(6102, 3938)
    await page.mouse.dblclick(at.x, at.y)
    assert(await until(async () => (await h.inspect()).editing === 'text'), 'a double click starts typing in the held text layer')
    // The presses of the double click may be refused as the start of a drag; typing may not.
    await designKit(() => { window.sent.length = 0 })
    await run('text.edit.caret', { index: 0 })
    await page.keyboard.type('Hi ', { delay: 20 })
    assert(await until(async () => (await node(label)).characters === 'Hi ' + start), 'typing changes the characters')
    await page.evaluate(id => window.remoteType(id, ' Ada'), label)
    assert(await until(async () => (await node(label)).characters === 'Hi ' + start + ' Ada'), 'both people\'s characters are kept')
    await page.keyboard.press('Escape')
    await page.keyboard.press('Escape')
    await run('text.set', { id: label, characters: 'Hi ' + start + ' Ada!' })
    assert.equal((await node(label)).characters, 'Hi ' + start + ' Ada!', 'an agent text.set is not refused')
    assert.equal(await refusals(), 0, 'typing and text.set name no holder')
    assert.equal(await textLeases(), 0, 'typing and text.set ask for no lease on the text layer')
    const opacity = (await node(label)).opacity
    await run('node.set', { ids: [label], props: { opacity: 0.4 } })
    assert(await until(async () => (await refusals()) > 0), 'restyling the held text layer names the holder')
    assert.equal((await node(label)).opacity, opacity, 'the refused restyle changes nothing')
    await setPeers(null, null)
  })
  await h.part('removal during text editing', async () => {
    await run('text.edit.begin', { id: label, caret: 1 })
    await page.evaluate(id => window.remoteEdit(id, null), label)
    assert(await until(() => designKit(() => window.sent.some(([m, p]) => m === 'host/notify' && p.title.includes('removed')))), 'remote deletion tells the editor why typing ended')
    assert.equal((await h.inspect()).editing, 'none')
  })
  assert(await designKit(() => window.sent.some(([method]) => method === 'kdmState/changed')), 'editing sent a change notification')
  await page.evaluate(() => window.devHost.connection().save())
  const saved = await designKit(async () => Array.from(await window.designKit.invoke('snapshot')))
  await page.evaluate(() => window.devHost.reload())
  assert(await until(() => designKit(() => !!window.designKit?.doc)))
  assert.deepEqual(await designKit(async () => Array.from(await window.designKit.invoke('snapshot'))), saved)
  assert.equal(await designKit(() => window.sent.filter(([m]) => m === 'kdmState/changed').length), 0)
  await h.finish()
} catch (error) {
  await h.finish(error)
}
