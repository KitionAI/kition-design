// From nothing to a design in three sizes, by hand: node tests/sizes.mjs [chromium|webkit]. An empty design asks
// what it is to be; a title is written; the page is made in two more sizes, which follow it; and it is exported.
import { newDesign, withEditor } from './editor.mjs'

await withEditor(
  async ({ page, kit, inspect, press, says, step, shot }) => {
    await kit.getByTestId('design-start').waitFor()
    step('no model is offered where the host has none', (await kit.getByTestId('design-ai-text').count()) === 0)
    await shot('start')
    await kit.getByTestId('design-size-square').click()
    await says('the page has the size that was chosen', async () => (await inspect()).pages[0].size, { width: 1080, height: 1080 })
    await says('and is there to be worked on', () => kit.getByTestId('design-start').count(), 0)

    await kit.getByTestId('design-canvas').focus()
    await page.keyboard.press('t')
    await press(120, 300)
    await kit.getByTestId('design-writing').waitFor({ state: 'attached' })
    await page.keyboard.type('Open day')
    await page.keyboard.press('Escape')
    await says('a title', async () => (await inspect()).pages[0].layers.map(({ text }) => text), ['Open day'])

    await kit.getByTestId('design-pages-adapt').click()
    step('the size it has is not offered', await kit.getByTestId('design-size-square').isDisabled())
    await kit.getByTestId('design-size-story').click()
    await kit.getByTestId('design-size-link').click()
    await shot('sizes')
    await kit.getByTestId('design-sizes-make').click()
    await says('two more sizes', async () => (await inspect()).pages.map(({ size }) => [size.width, size.height]), [[1080, 1080], [1080, 1920], [1200, 630]])

    // Another word in the first is another word in all of them.
    await kit.getByTestId('design-page-thumb').first().click()
    await kit.getByTestId('design-tab-layers').click()
    await kit.getByTestId('design-layer').first().click()
    await kit.getByTestId('design-canvas').focus()
    await page.keyboard.press('Enter')
    await kit.getByTestId('design-writing').waitFor({ state: 'attached' })
    await page.keyboard.type('Open house')
    await page.keyboard.press('Escape')
    await says('they follow the first', async () => (await inspect()).pages.map(({ layers }) => layers[0].text), ['Open house', 'Open house', 'Open house'])
    await shot('made')
  },
  { design: await newDesign() },
)
