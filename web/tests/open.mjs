// The editor on its sample design: node tests/open.mjs [chromium|webkit]. It opens the design, draws its
// pages, tells how many there are, offers its menus, and passes Kition Base's shared editor test
// (`checkCommonEditor`) without a page error; then an SVG, which has one page. With DESIGN_SHOTS set to a folder it saves a picture there.
import { readFileSync } from 'node:fs'
import { checkCommonEditor } from '@kition/base/dev-host/common-smoke'
import { withEditor } from './editor.mjs'

const manifest = JSON.parse(readFileSync(new URL('../../kit.json', import.meta.url), 'utf8'))

await withEditor(async ({ page, kit, agent, inspect, every, says, step, shot }) => {
  await says('facts', async () => (await kit.getByTestId('design-facts').innerText()).trim(), '3 pages')
  await says('every page is drawn in the strip', () => kit.locator('[data-testid="design-pages"] [data-drawn="true"]').count(), 3)
  const shapes = await kit.locator('.design-page .design-page-art').first().locator('g[data-layer]').count()
  const layers = every((await inspect()).pages[0].layers).length
  step('the first page has its layers', shapes === layers, `${shapes} of ${layers} layers`)
  const menus = await kit.locator('.kui-frame-top [data-kit-ui-id^="menu:"]').evaluateAll((items) => items.map((item) => item.getAttribute('data-kit-ui-id')))
  step('menus', menus.join(' ') === 'menu:File menu:Edit menu:Insert menu:Page menu:Arrange menu:View', menus.join(' '))
  await shot('open')
  await kit.getByTestId('design-layer').nth(2).click()
  await kit.getByTestId('design-font-size').first().waitFor()
  await shot('chosen')
  await kit.getByTestId('design-pages-adapt').click()
  await kit.getByTestId('design-size-link').click()
  await shot('another-size')
  await page.keyboard.press('Escape')
  await says('Escape closes the sizes', () => kit.getByTestId('design-sizes').count(), 0)
  for (const result of await checkCommonEditor(kit, { exports: manifest.exports.length, find: true, zoom: true })) step(result.step, result.ok, result.detail)

  const drawing = '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect id="Mark" width="80" height="100" fill="#C8102E"/></svg>'
  await page.setInputFiles('#file', { name: 'Mark.svg', mimeType: 'image/svg+xml', buffer: Buffer.from(drawing) })
  await says('an SVG opens as a design', async () => (await inspect().catch(() => null))?.pages.map((one) => one.layers.map((layer) => layer.name)), [['Mark']])
  await says('it is offered no more pages', () => kit.getByTestId('design-pages-add').count(), 0)

  // A ready design would take the place of what is there: the person is asked, and what comes meanwhile stays.
  const names = async () => (await inspect()).pages[0].layers.map(({ name }) => name)
  const replace = async (meanwhile) => {
    await kit.locator('[data-testid="design-ready"][data-drawn="true"]').first().click()
    await kit.getByTestId('design-replace').waitFor()
    await meanwhile()
    await kit.getByTestId('design-replace').getByTestId('confirm-btn').click()
    await kit.getByTestId('design-replace').waitFor({ state: 'detached' })
  }
  await kit.getByTestId('design-tab-ready').click()
  const [{ id: parent }] = (await inspect()).pages
  await replace(() => agent([{ command: 'shape.add', params: { parent, name: 'Theirs', frame: { x: 120, y: 20, width: 40, height: 40 } } }]))
  await page.waitForTimeout(500)
  await says('what came meanwhile is not replaced', names, ['Mark', 'Theirs'])
  await replace(async () => {})
  await says('what the person saw is', async () => (await names()).includes('Mark'), false)
})
