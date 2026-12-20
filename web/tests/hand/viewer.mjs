// Seed a saved document in the editor, then exercise the same bytes through a viewer connection.
import assert from 'node:assert/strict'
import { openHand } from './harness.mjs'

const [browser = 'chromium', segment] = process.argv.slice(2)
const { page, kit, designKit, inspect, run, node, view, settle, until, finish, mod } = await openHand('viewer', browser)
const by = (id) => kit.getByTestId('design-' + id)
const surface = kit.getByTestId('kit-canvas-surface')
const written = () => page.evaluate(() => ({
  files: [...window.devHost.files].map(([name, f]) => [name, f.version]),
  dirty: window.devHost.changes.some(change => change.dirty),
}))
const absent = async (...ids) => {
  for (const id of ids) assert.equal(await by(id).count(), 0, id)
}
const text = 'Doors open at nine'
try {
  const { id: empty } = await run('page.add', { name: 'Empty' })
  const { id: pageId } = await run('page.add', { name: 'Schedule' })
  const { id: frame } = await run('node.add', { kind: 'frame', parent: pageId, name: 'Poster', x: 0, y: 0, width: 400, height: 240 })
  const { id: title } = await run('text.add', { parent: frame, text, x: 20, y: 20, props: { fontFamily: 'Viewer fixture missing font' } })
  const { id: thread } = await run('comment.add', { body: 'Confirm the opening time', author: 'Designer', anchor: { page: String(pageId), ids: [String(title)] } })
  assert.ok((await designKit(() => window.designKit.query('missingFonts'))).families.length)
  await designKit(() => window.designKit.editor.save())
  const bytes = await page.evaluate(() => Array.from(new Uint8Array(window.devHost.files.get('Sample.kdesign').bytes)))
  const url = new URL(page.url())
  url.searchParams.set('role', 'viewer')
  await page.goto(url.href)
  await page.waitForFunction(() => document.getElementById('status')?.textContent.includes(' open in '))
  await page.evaluate(bytes => window.devHost.open('Viewer.kdesign', Uint8Array.from(bytes).buffer), bytes)
  assert.ok(await until(() => designKit(() => window.designKit?.readOnly && window.designKit.editor.host.init.document.path === 'Viewer.kdesign' && window.designKit.canvas.current?.view())))
  await by('page-' + pageId).click()
  assert.ok(await until(async () => (await inspect()).page === pageId))
  const before = await written()
  assert.equal(before.dirty, false)
  assert.deepEqual(before.files.find(([name]) => name === 'Viewer.kdesign'), ['Viewer.kdesign', 1])
  const beforeNode = await node(title)
  const version = () => page.evaluate(() => window.devHost.connection().ai.version())
  const originalVersion = await version()
  const selected = id => until(async () => (await inspect()).selection.includes(id))
  if (!segment || segment === 'open') {
    await settle()
    assert.equal(await kit.locator('[role=dialog], .kui-toast').count(), 0)
    const result = await page.evaluate(async ({ title, frame, pageId }) => {
      const { ai, model } = window.devHost.connection()
      const seen = await ai.inspect({})
      // The page's and the layer's reads are the editor's (page.inspect is closed to agents): the
      // host reads them, as the viewer's editor does; page.inspect names the page by its id.
      const read = await ai.run([{ command: 'page.inspect', params: { id: 'page:' + pageId } }, { command: 'node.get', params: { id: title } }], false, { origin: 'system' })
      const edit = { command: 'object.rename', params: { ids: [frame], name: 'Edited' } }
      const refused = []
      for (const call of [() => ai.run([edit], false), () => ai.run([edit], false, { draft: true }), () => model.batch({ ops: [{ op: 'command', id: edit.command, params: edit.params }] })]) {
        try { await call(); refused.push(null) } catch (error) { refused.push(error.data?.reason ?? error.data?.code) }
      }
      return { seen, read, refused }
    }, { title, frame, pageId })
    assert.ok(JSON.stringify(result.seen).includes('Schedule'))
    assert.ok(JSON.stringify(result.read.completed[0].result).includes('Poster'))
    assert.equal(result.read.completed[1].result.characters, text)
    assert.deepEqual(result.refused, ['read-only', 'read-only', 'read-only'])
    for (const [command, params] of [
      ...['comment.goto', 'comment.next', 'comment.previous', 'comment.markRead'].map(command => [command, { id: thread, author: 'dev-viewer' }]),
      ['select.setPaint', { targets: [{ id: title, fills: true, index: 0 }], paint: { rgb: '#EE0000' } }],
      ['text.edit.begin', { id: title }],
      ['text.edit.preedit', { text: 'Changed' }],
      ['text.preview', { command: 'text.style', params: { id: title, fontSize: 99 } }],
    ]) {
      // The person's steps (a comment's reader, `author` of comment.markRead, is the editor's, closed
      // to agents): the host sends them, and the viewer refuses every one.
      await assert.rejects(page.evaluate(step => window.devHost.connection().ai.run([step], false, { origin: 'system' }), { command, params }), /read.only/i, command)
    }
  }

  if (!segment || segment === 'panels') {
    await absent('right', 'toolbar', 'rail-assets', 'rail-variables', 'pages-add', 'share')
    await by('main-menu-button').click()
    await absent('main-menu-actions', 'main-menu-arrange', 'main-menu-preferences', 'main-menu-libraries')
    await by('main-menu-file').hover()
    await by('menu-file.export').waitFor()
    await absent('menu-file.properties', 'menu-file.import', 'menu-file.saveVersion')
    await page.keyboard.press('Escape')
    if (await by('main-menu').count()) await page.keyboard.press('Escape')
    await by('help').click()
    await kit.getByRole('menuitem', { name: /Keyboard shortcuts/i }).click()
    // The frame's list of shortcuts (CM-S8): the viewer's groups only.
    await by('shortcuts').waitFor()
    const groups = await by('shortcuts').locator('.kui-shortcuts-title').allTextContents()
    assert.ok(groups.includes('Zoom'), groups.join(','))
    assert.ok(!groups.includes('Transform') && !groups.includes('Arrange'), groups.join(','))
    await page.keyboard.press('Escape')
    await until(async () => (await by('shortcuts').count()) === 0)
    await by('page-' + empty).click()
    assert.ok(await until(async () => (await inspect()).page === empty))
    assert.doesNotMatch(await by('layers').innerText(), /get started|add a frame/i)
    await by('page-' + empty).dblclick()
    await by('page-' + empty).click({ button: 'right' })
    await absent('page-rename', 'page-menu')
    const order = (await inspect()).pages.map(p => p.id)
    await by('page-' + empty).dragTo(by('page-' + pageId))
    assert.deepEqual((await inspect()).pages.map(p => p.id), order)
    await by('page-' + empty).click()
    await by('comments').click()
    await kit.locator(`[data-testid="design-comments-panel-thread"][data-thread="${thread}"]`).click()
    await by('comment-thread').waitFor()
    assert.match(await by('comment-thread').innerText(), /Confirm the opening time/)
    assert.equal(await by('comment-thread').locator('textarea').count(), 0)
    await absent('comments-panel-new')
    const unread = await designKit(async id => (await window.designKit.query('comments', { page: 'all', author: 'dev-viewer' })).threads.find(t => t.id === String(id))?.unread, thread)
    assert.equal(unread, true)
    await page.keyboard.press('Escape')
    await by('comments').click()
    await by('page-' + pageId).click()
    const row = by('layer-' + frame)
    await row.dblclick()
    assert.ok(await selected(frame))
    await absent('layer-rename', 'layer-eye-' + frame, 'layer-lock-' + frame, 'design-panel')
    if (!(await by('layer-' + title).count())) await by('layer-toggle-' + frame).click()
    await by('layer-' + title).click()
    assert.ok(await selected(title))
    await by('layer-' + title).dragTo(by('page-' + empty))
    await settle()
    assert.deepEqual(await node(title), beforeNode)
    await row.click({ button: 'right' })
    await by('context-menu').waitFor()
    assert.ok(await selected(frame))
    assert.ok(await by('context-menu').getByRole('menuitem', { name: /^Copy\b/ }).count())
    assert.ok(await by('context-edit.selectAll').count())
    assert.doesNotMatch(await by('context-menu').innerText(), /paste|delete|cut\b|rename|group|new comment/i)
    await page.keyboard.press('Escape')
    await by('viewer-measure').click()
    await by('dev-canvas').waitFor()
    await by('viewer-measure').click()
    await by('dev-canvas').waitFor({ state: 'detached' })
    await by('present').click()
    await by('proto-present-player-screen').waitFor()
    assert.equal(await by('proto-present-device').count(), 0)
    await by('proto-present-options').click()
    assert.doesNotMatch(await by('proto-present-options-menu').innerText(), /responsive|fixed size/i)
    await by('proto-present-hints').click()
    await page.keyboard.press('Escape')
    await by('proto-present').waitFor({ state: 'detached' })
  }

  if (!segment || segment === 'input') {
    await by('tool-move').click()
    await designKit(() => window.designKit.viewTo('view.zoomFit'))
    const bounds = beforeNode.area
    const box = await surface.boundingBox()
    const v = await view()
    const area = (await inspect()).area
    const x = box.x + (bounds.x + bounds.width / 2 - area.x - v.x) * v.zoom
    const y = box.y + (bounds.y + bounds.height / 2 - area.y - v.y) * v.zoom
    await page.keyboard.down(mod)
    await page.mouse.click(x, y)
    await page.keyboard.up(mod)
    assert.ok(await selected(title))
    await by('viewer-selection').waitFor()
    if (browser === 'chromium') {
      await page.context().grantPermissions(['clipboard-read', 'clipboard-write'])
      await page.keyboard.press(mod + '+c')
      assert.ok(await until(async () => await designKit(() => navigator.clipboard.readText()) === text))
    }
    await page.mouse.dblclick(x, y)
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + 60, y + 40, { steps: 6 })
    await page.mouse.up()
    assert.equal((await inspect()).editing, 'none')
    await page.mouse.click(x, y, { button: 'right' })
    const menu = by('context-menu')
    await menu.waitFor()
    assert.ok(await menu.getByRole('menuitem', { name: /^Copy\b/ }).count())
    assert.ok(await by('context-edit.selectAll').count())
    assert.doesNotMatch(await menu.innerText(), /paste|delete|cut\b|group|arrange|rename|new comment/i)
    await by('context-edit.selectAll').click()
    assert.ok(await selected(frame))
    await page.keyboard.press(mod + '+x')
    await settle()
    assert.equal(await kit.locator('.kui-toast, [role=dialog]').count(), 0)
    const copied = await designKit(() => {
      const data = new DataTransfer()
      document.querySelector('.kui-app').dispatchEvent(new ClipboardEvent('copy', { bubbles: true, cancelable: true, clipboardData: data }))
      return data.getData('text/plain')
    })
    assert.ok(copied.length, 'Copy supplies clipboard data')
    for (const key of ['F2', 'i', 't', 'Enter', 'Backspace', 'Delete', mod + '+d', mod + '+k', 'Alt+3', 'Shift+i', mod + '+v', mod + '+s']) await page.keyboard.press(key)
    await surface.evaluate(el => {
      const data = new DataTransfer()
      data.setData('text/plain', 'Pasted words')
      el.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData: data }))
      data.items.add(new File(['<svg/>'], 'shape.svg', { type: 'image/svg+xml' }))
      el.dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true, dataTransfer: data }))
    })
    await settle()
    await absent('drop-hint', 'layer-rename', 'page-rename', 'actions', 'actions-palette', 'rail-assets')
    assert.equal(await kit.locator('[role=dialog]').count(), 0)
    assert.equal((await inspect()).tool, 'move')
    await surface.evaluate(el => {
      const data = new DataTransfer()
      data.items.add(new File(['<svg/>'], 'shape.svg', { type: 'image/svg+xml' }))
      el.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: data }))
    })
    await by('tool-hand').click()
    const was = await view()
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + 80, y + 50, { steps: 5 })
    await page.mouse.up()
    assert.ok(await until(async () => (await view()).x !== was.x))
    await page.keyboard.press(mod + '+=')
    assert.ok(await until(async () => (await view()).zoom > was.zoom))
  }
  await settle()
  assert.deepEqual(await node(title), beforeNode)
  assert.deepEqual(await version(), originalVersion)
  assert.deepEqual(await written(), before)
  console.log('PASS viewer ' + (segment ?? 'open, panels and input'))
  await finish()
} catch (error) {
  await finish(error)
}
