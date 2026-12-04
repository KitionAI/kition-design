// An imported file (.fig, .sketch) opens as an import and is not edited in place: its File menu
// offers Save as Kition design, which writes a .kdesign beside it with the same design and asks the
// host to open that file in this tab (G5). A .kdesign's File menu has no such row.
import assert from 'node:assert/strict'
import { openHand } from './harness.mjs'

const [browser = 'chromium'] = process.argv.slice(2)
const { page, kit, designKit, run, until, finish } = await openHand('save-as-design', browser, { search: 'locale=en-US&open=1' })
const by = (id) => kit.getByTestId('design-' + id)
const row = () => kit.getByRole('menuitem', { name: /Save as Kition design/ })
const fileMenu = async () => {
  await by('main-menu-button').click()
  await by('main-menu-file').hover()
}
try {
  await fileMenu()
  await by('menu-file.export').waitFor()
  assert.equal(await row().count(), 0, 'a .kdesign has no Save as Kition design row')
  await page.keyboard.press('Escape')
  if (await by('main-menu').count()) await page.keyboard.press('Escape')

  await run('node.add', { type: 'frame', name: 'Imported card', x: 0, y: 0, width: 200, height: 120 })
  const fig = await run('file.export', { format: 'fig' })
  assert.equal(typeof fig?.data, 'string', 'the experimental .fig export')
  await page.evaluate((data) => window.devHost.open('Designs/Kit.fig', Uint8Array.from(atob(data), (c) => c.charCodeAt(0)).buffer), fig.data)
  assert.ok(await until(() => designKit(() => window.designKit?.editor.host.init.document.path === 'Designs/Kit.fig' && window.designKit.canvas.current?.view()), 200))
  await fileMenu()
  await row().waitFor()
  await row().click()
  assert.ok(await until(() => page.evaluate(() => window.devHost.files.has('Designs/Kit.kdesign'))), 'the design is written beside the import')
  const opened = await page.evaluate(() => window.devHost.opens.map((o) => o.params))
  assert.deepEqual(opened.at(-1), { link: { path: '/Designs/Kit.kdesign' }, placement: 'tab' }, 'and the host is asked to open it in this tab')
  const bytes = await page.evaluate(() => Array.from(new Uint8Array(window.devHost.files.get('Designs/Kit.kdesign').bytes).slice(0, 38)))
  assert.equal(String.fromCharCode(...bytes.slice(30, 38)), 'mimetype', 'a native .kdesign')
  console.log('PASS save as Kition design')
  await finish()
} catch (error) {
  await finish(error)
}
