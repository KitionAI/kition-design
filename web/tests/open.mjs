// The editor on its sample design: node tests/open.mjs [chromium|webkit]. It opens the design, draws its
// pages, tells how many there are, offers its menus, and passes kition-sdk's shared editor test
// (`checkCommonEditor`) without a page error. With VISUAL_SHOTS set to a folder it saves a picture there.
import { readFileSync } from 'node:fs'
import { checkCommonEditor } from '@kition/sdk/dev-host/common-smoke'
import { withEditor } from './editor.mjs'

const manifest = JSON.parse(readFileSync(new URL('../../kit.json', import.meta.url), 'utf8'))

await withEditor(async ({ page, kit, inspect, every, says, step, shot }) => {
  await says('facts', async () => (await kit.getByTestId('visual-facts').innerText()).trim(), '3 pages')
  await says('every page is drawn in the strip', () => kit.locator('[data-testid="visual-pages"] [data-drawn="true"]').count(), 3)
  const shapes = await kit.locator('.visual-page .visual-page-art').first().locator('g[data-layer]').count()
  const layers = every((await inspect()).pages[0].layers).length
  step('the first page has its layers', shapes === layers, `${shapes} of ${layers} layers`)
  const menus = await kit.locator('.kui-frame-top [data-kit-ui-id^="menu:"]').evaluateAll((items) => items.map((item) => item.getAttribute('data-kit-ui-id')))
  step('menus', menus.join(' ') === 'menu:File menu:Edit menu:Insert menu:Page menu:Arrange menu:View', menus.join(' '))
  await shot('open')
  await kit.getByTestId('visual-layer').nth(2).click()
  await kit.getByTestId('visual-font-size').first().waitFor()
  await shot('chosen')
  await kit.getByTestId('visual-pages-adapt').click()
  await kit.getByTestId('visual-size-link').click()
  await shot('another-size')
  await page.keyboard.press('Escape')
  await says('Escape closes the sizes', () => kit.getByTestId('visual-sizes').count(), 0)
  for (const result of await checkCommonEditor(kit, { exports: manifest.exports.length, find: true, zoom: true })) step(result.step, result.ok, result.detail)
})
