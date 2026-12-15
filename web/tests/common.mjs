// KitCommon 1.0's shared editor test on the sample design, through the development host:
// node tests/common.mjs [chromium|webkit]. kition-sdk's `checkCommonEditor`
// (`@kition/sdk/dev-host/common-smoke`) checks what the editor frame draws for every kit: the status
// bar, File ▸ Export and Mod+Shift+E opening the export dialog with the manifest's formats and
// Cancel before Export, the File menu's rows in their order, the comments button and Mod+Alt+M, the
// command palette, the find bar (Mod+F) and the zoom control. It runs once the design is open and
// the engine's commands are in. Prints PASS or FAIL per step. Run it with no HTTP proxy set: the dev
// server is on loopback.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { chromium, webkit } from 'playwright'
import { createServer } from 'vite'
import { checkCommonEditor } from '@kition/sdk/dev-host/common-smoke'

const manifest = JSON.parse(readFileSync(new URL('../../kit.json', import.meta.url), 'utf8'))
const which = process.argv[2] === 'webkit' ? 'webkit' : 'chromium'
const server = await createServer({ configFile: new URL('../vite.config.ts', import.meta.url).pathname, server: { port: 0, host: '127.0.0.1' }, logLevel: 'error' })
await server.listen()
const origin = `http://127.0.0.1:${server.httpServer.address().port}`
const browser = await (which === 'webkit' ? webkit : chromium).launch()
let failures = 0
try {
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage()
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto(`${origin}/dev.html?modes=menus&locale=en-US`)
  await page.waitForFunction(() => document.getElementById('status')?.textContent?.includes(' open in '), null, { timeout: 90000 })
  const kit = await (await page.waitForSelector('#kit')).contentFrame()
  // The design is open and its commands are in: the canvas is drawn and File ▸ Export ▸ is there.
  await kit.getByTestId('kit-canvas-surface').waitFor({ state: 'visible', timeout: 30000 })
  await kit.locator('.kui-frame-top [data-kit-ui-id="menu:File"]').first().click()
  await kit.locator('.kui-popover [data-kit-ui-id="menu:File/Export"]').first().waitFor({ state: 'visible', timeout: 30000 })
  await kit.locator('.kui-app').first().press('Escape')
  const results = await checkCommonEditor(kit, { exports: manifest.exports.length, comments: true, find: true, zoom: true })
  for (const result of results) {
    if (!result.ok) failures += 1
    console.log(`${result.ok ? 'PASS' : 'FAIL'} ${manifest.id} ${result.step} - ${result.detail}`)
  }
  // Two named layers exercise the frame's multi-file naming and Design's proportional pixel bounds.
  const ids = await kit.evaluate(async () => {
    const { run, inspect } = window.designKit
    const add = (name, width, height) => run('node.add', { kind: 'rectangle', parent: inspect.page, name, width, height, x: 0, y: 0 })
    const wide = await add('Proof wide', 30, 10)
    const tall = await add('Proof tall', 10, 20)
    return [wide.id, tall.id]
  })
  const mod = await kit.evaluate(() => /Mac|iPhone|iPad/i.test(navigator.platform) ? 'Meta' : 'Control')
  await kit.locator('.kui-app').press(`${mod}+f`)
  const query = kit.getByTestId('design-find-bar-input')
  const names = kit.getByRole('combobox', { name: 'Layer names', exact: true })
  await names.selectOption('neither')
  await query.fill('Proof ')
  await kit.getByRole('button', { name: 'Find All', exact: true }).click()
  await kit.waitForFunction(() => window.designKit.inspect.selection.length === 0)
  await names.selectOption('both')
  await kit.getByRole('button', { name: 'Find All', exact: true }).click()
  await kit.waitForFunction(ids => JSON.stringify(window.designKit.inspect.selection) === JSON.stringify(ids), ids)
  await kit.getByTestId('design-find-bar-close').click()

  // The export dialog, from File ▸ Export ▸ More Export Options… (the top bar has no export button).
  const openExport = async () => {
    await kit.locator('.kui-frame-top [data-kit-ui-id="menu:File"]').first().click()
    await kit.getByTestId('design-file-export-menu').hover()
    await kit.getByTestId('design-file-export-more').click()
  }
  await openExport()
  const part = (id) => kit.getByTestId(`design-export-dialog-${id}`)
  await part('scope-selection').click()
  await part('field-sizing').selectOption('pixels')
  await part('field-size-preset').selectOption('A6')
  assert.equal(await part('field-size-width-input').inputValue(), '297')
  assert.equal(await part('field-size-height-input').inputValue(), '420')
  await part('field-perObject').click()
  await part('file-name').fill('Review')
  const before = await page.evaluate(() => window.devHost.exportNames.length)
  await part('export').click()
  await kit.getByTestId('design-export-dialog').waitFor({ state: 'hidden' })
  const written = await page.evaluate(start => window.devHost.exportNames.slice(start).sort(), before)
  assert.deepEqual(written, ['Review-Proof tall.png', 'Review-Proof wide.png'])
  const dimensions = await page.evaluate(names => names.map(name => {
    const file = [...window.devHost.files].find(([path]) => path.split('/').pop() === name)[1]
    const png = new DataView(file.bytes)
    return [png.getUint32(16), png.getUint32(20)]
  }), written)
  assert.deepEqual(dimensions, [[210, 420], [297, 99]])
  await openExport()
  await part('format').selectOption('svg')
  assert.equal(await part('field-size-preset').count(), 0)
  await part('field-perObject').click()
  await part('file-name').fill('Vector proof')
  await part('export').click()
  await kit.getByTestId('design-export-dialog').waitFor({ state: 'hidden' })
  assert.deepEqual(await page.evaluate(start => window.devHost.exportNames.slice(start), before + written.length), ['Vector proof.svg'])
  // The prototype uses its own clock even after a still export with per-layer options.
  await openExport()
  await part('format').selectOption('mp4')
  await part('scope-prototype').click()
  assert.equal(await part('field-perObject').count(), 0)
  for (const [key, value] of [['duration', '250'], ['fps', '4']]) {
    const input = part(`field-${key}-input`)
    await input.fill(value)
    await input.press('Tab')
    assert.equal(await input.inputValue(), value)
  }
  await part('file-name').fill('Flow proof')
  await part('export').click()
  await kit.getByTestId('design-export-dialog').waitFor({ state: 'hidden', timeout: 30000 })
  assert.equal(await page.evaluate(() => {
    const movie = [...window.devHost.files].find(([path]) => path.split('/').pop() === 'Flow proof.mp4')
    const bytes = new Uint8Array(movie?.[1].bytes ?? [])
    return new TextDecoder().decode(bytes.slice(4, 8))
  }), 'ftyp')
  if (errors.length) failures += 1
  console.log(`${errors.length ? 'FAIL' : 'PASS'} no page errors${errors.length ? ` - ${errors.join(' | ')}` : ''}`)
} finally {
  await browser.close()
  await server.close()
}
console.log(`${which}: ${failures ? `${failures} failed` : 'all passed'}`)
process.exit(failures ? 1 : 0)
