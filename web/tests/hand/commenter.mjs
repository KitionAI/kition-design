// A person who may only comment (`?role=commenter`, `document.comments.canComment` on a read-only
// design) runs the kit's comment commands (`kit.json` `collaboration.comments.commands`): a thread
// on a layer, a reply, a reaction and resolving it are written as them, while every other edit is
// refused and the layers stay as they were.
import assert from 'node:assert/strict'
import { openHand } from './harness.mjs'

const [browser = 'chromium'] = process.argv.slice(2)
const { page, designKit, run, node, until, finish } = await openHand('commenter', browser)
try {
  const { id: pageId } = await run('page.add', { name: 'Review' })
  const { id: frame } = await run('node.add', { kind: 'frame', parent: pageId, name: 'Card', x: 0, y: 0, width: 300, height: 200 })
  await designKit(() => window.designKit.editor.save())
  const bytes = await page.evaluate(() => Array.from(new Uint8Array(window.devHost.files.get('Sample.kdesign').bytes)))
  const url = new URL(page.url())
  url.searchParams.set('role', 'commenter')
  await page.goto(url.href)
  await page.waitForFunction(() => document.getElementById('status')?.textContent.includes(' open in '))
  await page.evaluate(bytes => window.devHost.open('Review.kdesign', Uint8Array.from(bytes).buffer), bytes)
  assert.ok(await until(() => designKit(() => window.designKit?.readOnly && window.designKit.editor.host.init.document.path === 'Review.kdesign' && window.designKit.canvas.current?.view()), 200))
  const before = await node(frame)
  const editorRun = (command, params) => designKit(([command, params]) => window.designKit.editor.run(command, params), [command, params])
    .then(answer => (typeof answer === 'string' ? JSON.parse(answer) : answer))
  const threads = () => designKit(async () => (await window.designKit.query('comments', { page: 'all' })).threads)

  // As the comments panel writes them: as the person the host names.
  const who = await designKit(() => window.designKit.editor.host.init.document.comments)
  const added = await editorRun('comment.add', { body: 'Is this the final size?', anchor: { page: String(pageId), ids: [String(frame)] }, author: who.me, name: who.name })
  assert.ok(added?.id, 'the commenter starts a thread: ' + JSON.stringify(added))
  assert.ok(await until(async () => (await threads()).some(t => t.id === String(added.id))))
  const thread = (await threads()).find(t => t.id === String(added.id))
  assert.equal(thread.comments[0].author, 'dev-commenter', 'written as the commenter')
  await editorRun('comment.reply', { id: added.id, body: 'Asking the team', author: who.me, name: who.name })
  await editorRun('comment.react', { id: added.id, emoji: '👍', author: who.me })
  await editorRun('comment.resolve', { id: added.id })
  const after = (await threads()).find(t => t.id === String(added.id))
  assert.equal(after.comments.length, 2, 'the reply is written')
  assert.equal(after.resolved, true, 'the thread is resolved')

  // Every other edit is refused: the layer stays as it was.
  const refused = await editorRun('object.rename', { ids: [frame], name: 'Renamed' }).then(answer => answer ?? 'refused', error => String(error))
  assert.ok(refused === 'refused' || /read.only/i.test(refused), String(refused))
  await assert.rejects(page.evaluate(id => window.devHost.connection().ai.run([{ command: 'object.rename', params: { ids: [id], name: 'Renamed' } }], false), frame), /read.only/i)
  assert.deepEqual(await node(frame), before)
  console.log('PASS commenter')
  await finish()
} catch (error) {
  await finish(error)
}
