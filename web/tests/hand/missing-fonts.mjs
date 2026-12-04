// Fonts are not in the file (G12): a design whose text names a font this editor lacks opens with
// Missing fonts, which lists the family and its text layers; the file holds the family's name only.
import assert from 'node:assert/strict'
import { openHand } from './harness.mjs'

const [browser = 'chromium'] = process.argv.slice(2)
const { page, kit, designKit, run, until, finish } = await openHand('missing-fonts', browser)
const FAMILY = 'Missing fixture family'
try {
  const { id: frame } = await run('node.add', { type: 'frame', name: 'Card', x: 0, y: 0, width: 300, height: 120 })
  await run('text.add', { parent: frame, text: 'Hello', x: 10, y: 10, props: { fontFamily: FAMILY } })
  await designKit(() => window.designKit.editor.save())
  const bytes = await page.evaluate(() => Array.from(new Uint8Array(window.devHost.files.get('Sample.kdesign').bytes)))
  await page.evaluate((bytes) => window.devHost.open('Fonts.kdesign', Uint8Array.from(bytes).buffer), bytes)
  assert.ok(await until(() => designKit(() => window.designKit?.editor.host.init.document.path === 'Fonts.kdesign' && window.designKit.canvas.current?.view()), 200))
  const dialog = kit.getByTestId('design-dialog-missing-fonts')
  await dialog.waitFor()
  assert.match(await dialog.innerText(), new RegExp(FAMILY), 'Missing fonts names the family')
  await kit.getByTestId('design-missing-close').click()
  await dialog.waitFor({ state: 'detached' })
  const names = await page.evaluate(async () => {
    const data = new Uint8Array(window.devHost.files.get('Fonts.kdesign').bytes)
    const out = []
    for (let i = 0; i + 46 < data.length; i++) {
      if (data[i] === 0x50 && data[i + 1] === 0x4b && data[i + 2] === 1 && data[i + 3] === 2) {
        const n = data[i + 28] | (data[i + 29] << 8)
        out.push(new TextDecoder().decode(data.slice(i + 46, i + 46 + n)))
      }
    }
    return out
  })
  assert.deepEqual(names.sort(), ['content.json', 'meta.json', 'mimetype'], 'no font files in the design')
  console.log('PASS missing fonts')
  await finish()
} catch (error) {
  await finish(error)
}
