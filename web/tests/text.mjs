// Words written on the page: node tests/text.mjs [chromium|webkit]. A text is written in where it lies, by lines
// as the engine breaks them; parts of it look otherwise; typing is one step to undo.
import { withEditor } from './editor.mjs'

await withEditor(async ({ page, kit, canvas, agent, inspect, press, says, step, until, undo, shot, mod }) => {
  const [{ id: parent }] = await agent([{ command: 'page.insert', params: { width: 1000, height: 1000, name: 'Words' } }])
  const [text] = await agent([{ command: 'text.add', params: { parent, text: 'Hello big world', fontSize: 100, frame: { x: 100, y: 100, width: 520 } } }])
  const ON = 3
  const read = async (id = text.id) => (await agent([{ command: 'layer.get', params: { id } }]))[0]
  const words = async () => (await read()).text
  await until(() => kit.getByTestId('design-page-thumb').count(), 4)
  await kit.getByTestId('design-page-thumb').nth(ON).click()
  await canvas.focus()
  await page.keyboard.press(`${mod}+0`)
  await page.waitForTimeout(100)

  await press(200, 160, { on: ON })
  await press(200, 160, { on: ON, clicks: 2 })
  const field = kit.getByTestId('design-writing')
  await field.waitFor({ state: 'attached' })
  await says('two presses choose all its words', () => field.evaluate((input) => [input.selectionStart, input.selectionEnd]), [0, 15])
  await page.keyboard.press('End')
  await page.keyboard.type(', again')
  await says('what is typed is in the design', words, 'Hello big world, again')
  await undo()
  await says('typing is one step', words, 'Hello big world')
  await says('and the field follows', () => field.inputValue(), 'Hello big world')

  // The second line begins where the engine broke the first.
  // The browser's own: it goes by the machine the test runs on.
  await page.keyboard.press('ControlOrMeta+a')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowDown')
  const second = await field.evaluate((input) => input.selectionStart)
  step('Down goes a line down as it is drawn', second === 10, `character ${second}`)
  await page.keyboard.press('ArrowUp')
  await says('and Up back', () => field.evaluate((input) => input.selectionStart), 0)

  for (let count = 0; count < 5; count += 1) await page.keyboard.press('Shift+ArrowRight')
  await page.keyboard.press(`${mod}+b`)
  await says('Cmd+B makes the chosen part bold', async () => (await read()).ranges, [{ start: 0, end: 5, fontWeight: 700 }])
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.type('Oh ')
  const parts = async () => (await read()).ranges?.map(({ start, end }) => [start, end])
  await says('what is typed at the start looks like what follows it', parts, [[0, 8]])
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('End')
  for (let count = 0; count < 5; count += 1) await page.keyboard.press('Shift+ArrowLeft')
  await page.keyboard.press(`${mod}+b`)
  await says('another part is bold', parts, [[0, 8], [13, 18]])
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.type('x')
  await says('a part goes along with what is typed before it', parts, [[0, 8], [14, 19]])
  await page.keyboard.press('Backspace')
  await says('and comes back with it', parts, [[0, 8], [13, 18]])
  await shot('text')

  // What an input method composes is shown, and its Enter ends nothing.
  await field.evaluate((input) => {
    input.setSelectionRange(input.value.length, input.value.length)
    input.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true }))
    input.value += '你好'
    input.dispatchEvent(new InputEvent('input', { bubbles: true, isComposing: true }))
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', keyCode: 229, bubbles: true }))
    input.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true, data: '你好' }))
  })
  await says('composed words are in the design', words, 'Oh Hello big world你好')
  step('and the text is still written in', (await field.count()) === 1)
  await page.keyboard.press('Escape')
  await says('Escape ends it', () => field.count(), 0)

  const layers = async () => (await inspect()).pages[ON].layers.length
  await page.keyboard.press('t')
  await press(300, 700, { on: ON })
  await field.waitFor({ state: 'attached' })
  await page.keyboard.type('New words')
  await says('T and a press write a new text', async () => (await inspect()).pages[ON].layers.at(-1).text, 'New words')
  await page.keyboard.press('Escape')
  await page.keyboard.press('t')
  await press(300, 900, { on: ON })
  await field.waitFor({ state: 'attached' })
  await page.keyboard.press('Escape')
  await says('one without words is not kept', layers, 2)
})
