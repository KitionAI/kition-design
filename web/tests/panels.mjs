// The panels: node tests/panels.mjs [chromium|webkit]. What the chosen layer looks like, the layers' list, the
// brand, and the page.
import { withEditor } from './editor.mjs'

await withEditor(async ({ page, kit, canvas, agent, inspect, press, says, step, until, undo, shot, mod }) => {
  const [{ id: parent }] = await agent([{ command: 'page.insert', params: { width: 1000, height: 1000, name: 'Panels' } }])
  const [square, text] = await agent([
    { command: 'shape.add', params: { parent, name: 'Square', frame: { x: 100, y: 100, width: 300, height: 300 }, fill: { color: { rgb: '#FF0000' } } } },
    { command: 'text.add', params: { parent, name: 'Title', text: 'Title', fontSize: 80, frame: { x: 100, y: 600 } } },
  ])
  const ON = 3
  const read = async (id) => (await agent([{ command: 'layer.get', params: { id } }]))[0]
  await until(() => kit.getByTestId('visual-page-thumb').count(), 4)
  await kit.getByTestId('visual-page-thumb').nth(ON).click()
  await canvas.focus()
  await page.keyboard.press(`${mod}+0`)
  await page.waitForTimeout(100)

  const rows = () => kit.getByTestId('visual-layer').evaluateAll((all) => all.map((row) => row.dataset.layer))
  await says('the list has the front first', rows, [text.id, square.id])
  await kit.locator(`[data-layer="${square.id}"][data-testid="visual-layer"]`).click()
  const field = async (name, value) => {
    // The test id is on the field, or on the box around it.
    const box = kit.locator(`[data-testid="${name}"] input, input[data-testid="${name}"]`).first()
    await box.fill(String(value))
    await box.press('Enter')
  }
  await field('visual-x', 250)
  await says('X moves', async () => (await read(square.id)).frame.x, 250)
  await field('visual-opacity', 40)
  await says('opacity', async () => (await read(square.id)).opacity, 0.4)
  await field('visual-corners', 24)
  await says('corners', async () => (await read(square.id)).corners?.topLeft, 24)
  await kit.getByTestId('visual-shadow').click()
  await says('a shadow', async () => (await read(square.id)).effects?.shadow?.blur, 24)

  await kit.getByTestId('visual-fill').click()
  await kit.getByTestId('visual-fill-picker-hex').fill('#00FF00')
  await kit.getByTestId('visual-fill-picker-hex').press('Enter')
  await says('a color by its number', async () => (await read(square.id)).fill?.color?.rgb?.toUpperCase(), '#00FF00')
  await kit.getByTestId('visual-fill-brand').locator('button').first().click()
  const { swatches } = await inspect()
  await says('a color of the brand', async () => (await read(square.id)).fillSwatch, swatches[0].id)
  await shot('fill')
  await page.keyboard.press('Escape')

  await press(150, 650, { on: ON })
  await field('visual-font-size', 120)
  await says('the size of letters', async () => (await read(text.id)).fontSize, 120)
  await shot('panels')

  const row = kit.locator(`[data-layer="${square.id}"][data-testid="visual-layer"]`)
  await row.hover()
  await row.getByTestId('visual-layer-eye').click()
  await says('the eye hides', async () => (await read(square.id)).hidden, true)
  await undo()
  await row.getByTestId('visual-layer-lock').click()
  await says('the padlock locks', async () => (await read(square.id)).locked, true)
  await press(900, 900, { on: ON })
  await press(300, 250, { on: ON })
  await says('a locked layer is not under the hand', () => kit.locator('.visual-marks [data-chosen]').count(), 0)

  // Words are found on any page, and others put there.
  await page.keyboard.press(`${mod}+f`)
  await kit.getByTestId('visual-find-bar-input').fill('title')
  await says('the text that is found is chosen', () => kit.locator('.visual-marks [data-chosen]').count(), 1)
  await kit.getByTestId('visual-find-bar-input').press('Escape')
  await page.keyboard.press('Escape')

  // Nothing is chosen: the page, and the brand.
  await kit.getByTestId('visual-add-color').click()
  await says('a color more in the brand', async () => (await inspect()).swatches.length, swatches.length + 1)
  await kit.getByTestId('visual-page-name').fill('Cover')
  await kit.getByTestId('visual-page-name').press('Enter')
  await says('the page has another name', async () => (await inspect()).pages[ON].name, 'Cover')
  step('its menu is there', (await kit.getByTestId('visual-page-more').count()) === 4)
})
