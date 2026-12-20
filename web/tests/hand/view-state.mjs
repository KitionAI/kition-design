// The person's view of a design kept by the host (`?view-state=1`, Kit UI protocol section 7n; G7)
// and the threads they read (G6): the page shown, the camera and the read threads are kept with the
// host, never in the file; opened again, the design shows that page with that camera, and a thread
// read before is still read (one that got a message since is unread again).
import assert from 'node:assert/strict'
import { openHand } from './harness.mjs'

const [browser = 'chromium'] = process.argv.slice(2)
const { page, designKit, run, inspect, view, until, finish } = await openHand('view-state', browser, { search: 'locale=en-US&view-state=1' })
const PATH = 'Sample.kdesign'
const kept = () => page.evaluate((path) => window.devHost.history.viewState(path).state, PATH)
const near = (a, b, by = 0.5) => Math.abs(a - b) <= by
const threads = () => designKit(async () => (await window.designKit.query('comments', { page: 'all', author: window.designKit.editor.host.init.document.comments.me })).threads)
const opened = () => until(() => designKit(() => Boolean(window.designKit?.canvas.current?.view() && window.designKit.keptView.ready)), 300)
try {
  const { id: second } = await run('page.add', { name: 'Second' })
  await run('node.add', { kind: 'frame', parent: second, name: 'There', x: 800, y: 600, width: 200, height: 120 })
  const { id: thread } = await run('comment.add', { body: 'Read me', author: 'user:other', anchor: { page: String(second), point: { x: 900, y: 650 } } })
  await run('page.select', { id: second })
  assert.ok(await until(async () => (await inspect()).page === second))
  const me = await designKit(() => window.designKit.editor.host.init.document.comments.me)
  await run('comment.markRead', { id: thread, author: me })
  await designKit(() => { const h = window.designKit.canvas.current; h.zoomTo(1.5); h.panTo(120, 80) })
  const shown = await view()
  const area = (await inspect()).area
  const camera = { x: shown.x + area.x, y: shown.y + area.y, zoom: shown.zoom }
  assert.ok(await until(async () => {
    const state = await kept()
    return state?.v === 1 && state.page === String(second) && near(state.camera?.x, camera.x) && near(state.camera?.zoom, camera.zoom, 1e-6) && state.read?.some((r) => r.id === String(thread))
  }, 80), 'the host keeps the page, the camera and the read thread: ' + JSON.stringify(await kept()))
  await designKit(() => window.designKit.editor.save())
  const bytes = await page.evaluate((path) => new TextDecoder('latin1').decode(new Uint8Array(window.devHost.files.get(path).bytes)), PATH)
  assert.ok(!bytes.includes('readBy') && !bytes.includes('"camera"'), 'nothing of the view is in the file')

  await page.evaluate(() => window.devHost.reload())
  assert.ok(await opened(), 'the design opens again')
  assert.ok(await until(async () => (await inspect()).page === second), 'on the page the person showed')
  const back = await view()
  const backArea = (await inspect()).area
  assert.ok(near(back.x + backArea.x, camera.x) && near(back.y + backArea.y, camera.y) && near(back.zoom, camera.zoom, 1e-6), 'with the camera they left: ' + JSON.stringify({ back, camera }))
  assert.ok(await until(async () => (await threads()).find((t) => t.id === String(thread))?.unread === false), 'the thread they read is still read')

  // A reply since: unread again after the next open.
  await run('comment.reply', { id: thread, body: 'One more', author: 'user:other' })
  await designKit(() => window.designKit.editor.save())
  await page.evaluate(() => window.devHost.reload())
  assert.ok(await opened())
  await page.waitForTimeout(500)
  assert.equal((await threads()).find((t) => t.id === String(thread))?.unread, true, 'a thread with a message since is unread')
  console.log('PASS view state')
  await finish()
} catch (error) {
  await finish(error)
}
