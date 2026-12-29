// A finished design without drawing one, by hand: node tests/make.mjs [chromium|webkit]. The model (scripted here)
// writes the words of a sentence and changes a page; a ready design and a logo are picked; the look and the
// arrangement change under the same words; and words are taken hold of where they are.
import { newDesign, withEditor } from './editor.mjs'

const SAID = {
  kind: 'poster',
  words: { title: 'Read a\nThick Book', kicker: 'Corner Books', subtitle: 'Bring the one you are in', details: ['Saturday 15:00', 'Second floor'], action: 'Come by' },
  // One of them is made up: it is passed over, and another takes its place.
  picks: [{ arrangement: 'arch', look: 'plum' }, { arrangement: 'nonsense', look: 'plum' }, { arrangement: 'loud', look: 'signal' }],
}

await withEditor(
  async ({ page, kit, canvas, inspect, every, at, says, step, undo, shot }) => {
    const answers = (...all) => page.evaluate((list) => window.devHost.scriptGenerate(...list), all)
    const texts = async (on = 0) => every((await inspect()).pages[on]?.layers ?? []).flatMap(({ text }) => (text ? [text] : []))
    const pages = async () => (await inspect()).pages.length
    const colors = async () => (await inspect()).swatches.map(({ color }) => color.rgb)
    const tab = async (side) => {
      const button = kit.getByTestId(`design-tab-${side}`)
      if ((await button.getAttribute('aria-pressed')) !== 'true') await button.click()
    }
    const card = (testId, nth) => kit.locator(`[data-testid="${testId}"][data-drawn="true"]`).nth(nth)

    // A sentence becomes four designs; nothing is on the page before one is picked.
    await kit.getByTestId('design-start').waitFor()
    await answers({ text: `Here you are:\n\`\`\`json\n${JSON.stringify(SAID)}\n\`\`\`` })
    await kit.getByTestId('design-ai-text').fill('A poster for our book club, Saturday at 3 pm, Corner Books')
    await kit.getByTestId('design-ai-go').click()
    await says('a sentence becomes four designs', () => kit.locator('[data-testid="design-ai-draft"][data-drawn="true"]').count(), 4)
    step('the page is still empty', !(await inspect()).pages[0].layers?.length)
    await shot('ai')
    await card('design-ai-draft', 0).click()
    await says('the one that is picked is on the page', async () => (await texts()).toSorted(), ['Bring the one you are in', 'Come by', 'Corner Books', 'Read a\nThick Book', 'Saturday 15:00', 'Second floor'])
    await card('design-ai-draft', 1).click()
    await says('another one takes its place', async () => [await pages(), (await texts()).includes('Read a\nThick Book')], [1, true])

    // The page is changed by a sentence, as one step.
    const [before, wore] = [await texts(), await colors()]
    await answers({ text: JSON.stringify({ texts: [{ id: 't2', text: 'Read On' }], look: 'night' }) })
    await kit.getByText('Change this page').click()
    const change = async (wish) => {
      await kit.getByTestId('design-ai-text').fill(wish)
      await kit.getByTestId('design-ai-text').press('Enter')
    }
    await change('A shorter title, darker colors')
    await says('a sentence changes the page', async () => [(await texts()).includes('Read On'), (await colors()).join() !== wore.join()], [true, true])
    await canvas.focus()
    await undo()
    await says('in one step', async () => [await texts(), await colors()], [before, wore])
    // Colors no look has, with the words as they are, and arranged another way too.
    const blue = { paper: '#EAF3FB', ink: '#0E2A47', main: '#1565C0', accent: '#4FA3E0', soft: '#CFE3F5' }
    await answers({ text: JSON.stringify({ colors: blue }) }, { text: JSON.stringify({ colors: blue, arrangement: 'bands' }) })
    for (const wish of ['All in blue', 'In blue, and laid out another way']) {
      await change(wish)
      await says(`${wish}: its colors`, async () => [(await colors())[0], (await colors())[2]], [blue.paper, blue.main])
      await canvas.focus()
      await undo()
      await says(`${wish}: one step`, async () => [await texts(), await colors()], [before, wore])
    }
    // Larger letters stay on the page.
    const heading = async () => every((await inspect()).pages[0].layers).filter(({ name }) => name === 'Title')[0]
    const size = (await heading()).fontSize
    await answers({ text: JSON.stringify({ sizes: [{ id: 't2', by: 1.8 }] }) })
    await change('A much larger title')
    await says('the title is larger', async () => (await heading()).fontSize > size, true)
    step('and on the page', (await heading()).frame.width <= 1080 && !(await inspect()).pages[0].layers.some(({ frame }) => frame.x + frame.width > 1081 && frame.x > 0))
    await canvas.focus()
    await undo()
    await says('it is as before', async () => [await texts(), (await heading()).fontSize], [before, size])
    // The answers that no design can be made of.
    await answers({ refuse: 'quota' }, { text: 'I would rather talk about books.' }, { text: '{"options":["Bring a book","Bring what you read","Come and read"]}' })
    await change('Again')
    await says('without credits it says so', () => kit.getByTestId('design-ai-refusal').innerText(), 'There are no AI credits left')
    await change('And again')
    await says('an answer that is none changes nothing', async () => [await kit.getByTestId('design-ai-refusal').innerText(), await texts()], ['The answer could not be used. Try once more.', before])

    // A press on words means the words, not the column they are set in; other ones are offered for them.
    const where = async (text) => {
      const { id } = every((await inspect()).pages[0].layers).find((one) => one.text === text)
      return canvas.evaluate((stage, name) => {
        const box = stage.querySelector(`[data-layer="${name}"]`).getBoundingClientRect()
        const table = stage.getBoundingClientRect()
        return { x: box.x - table.x + box.width / 2, y: box.y - table.y + box.height / 2, id: `layer:${name}` }
      }, id.replace('layer:', ''))
    }
    const press = async (text) => {
      const [box, spot] = [await canvas.boundingBox(), await where(text)]
      await page.mouse.click(box.x + spot.x, box.y + spot.y)
      return spot.id
    }
    const marked = () => kit.locator('.design-marks [data-chosen]').evaluateAll((all) => all.map((mark) => mark.dataset.chosen))
    const subtitle = await press('Bring the one you are in')
    await says('a press chooses the words themselves', marked, [subtitle])
    await kit.getByTestId('design-rewrite').click()
    await kit.getByTestId('design-rewrite-other').click()
    await kit.getByTestId('design-rewrite-option').first().click()
    await says('other words are taken', async () => (await texts()).includes('Bring a book'), true)

    // Dragged, they alone move, whatever they are set beside.
    const title = 'Read a\nThick Book'
    const [box, from, other] = [await canvas.boundingBox(), await where(title), await where('Saturday 15:00')]
    await page.mouse.move(box.x + from.x, box.y + from.y)
    await page.mouse.down()
    await page.mouse.move(box.x + from.x + 20, box.y + from.y + 20, { steps: 4 })
    await page.mouse.move(box.x + from.x + 30, box.y + from.y + 40, { steps: 4 })
    await page.mouse.up()
    await says('a drag moves the words', async () => { const to = await where(title); return Math.abs(to.x - from.x - 30) < 8 && Math.abs(to.y - from.y - 40) < 8 }, true)
    await says('and no others', async () => { const now = await where('Saturday 15:00'); return Math.hypot(now.x - other.x, now.y - other.y) < 1.5 }, true)
    await undo()
    await says('as one step', async () => { const now = await where(title); return Math.hypot(now.x - from.x, now.y - from.y) < 1.5 }, true)

    // The same words another way, and other colors.
    await tab('style')
    const words = await texts()
    const structure = async () => every((await inspect()).pages[0].layers).map(({ kind }) => kind).join()
    const [set, was] = [await structure(), await colors()]
    await card('design-arrangement', 4).click()
    await says('another arrangement has the same words', async () => [(await structure()) !== set, (await texts()).join(' ').replace(/\s+/g, ' ').split(' ').toSorted()], [true, words.join(' ').replace(/\s+/g, ' ').split(' ').toSorted()])
    await kit.getByTestId('design-look-lagoon').click()
    await says('and other colors', async () => (await colors()).join() !== was.join(), true)
    await shot('style')

    // Work of the person's own is not written over: the logo goes on a page of its own.
    await tab('ready')
    await kit.getByTestId('design-ready-kind-logo').click()
    await kit.getByTestId('design-logo-name').fill('Little Oven')
    await kit.getByTestId('design-logo-about').fill('bread')
    await page.waitForTimeout(600)
    await card('design-ready', 0).click()
    await says('a logo of a name is on a page of its own', async () => [await pages(), (await texts(1)).join(' ').replace(/\s+/g, ' ').includes('Little Oven')], [2, true])
    await shot('logo')

    // What is added is seen and chosen, and the pages cannot be scrolled away.
    await tab('things')
    const layers = async () => (await inspect()).pages[1].layers.length
    const count = await layers()
    await kit.getByTestId('design-add-shape.ellipse').click()
    await says('a press adds a shape', async () => [await layers(), (await marked()).length], [count + 1, 1])
    const middle = await canvas.boundingBox()
    await page.mouse.move(middle.x + middle.width / 2, middle.y + middle.height / 2)
    await page.mouse.wheel(20000, 20000)
    await page.waitForTimeout(150)
    const [top, low] = [await at(0, 0, 1), await at(1000, 1000, 1)]
    const across = Math.min(low.x, middle.x + middle.width) - Math.max(top.x, middle.x)
    const down = Math.min(low.y, middle.y + middle.height) - Math.max(top.y, middle.y)
    step('the pages stay in sight', across > 100 && down > 100, `${Math.round(across)} × ${Math.round(down)}`)
    step('a scrollbar shows where it is', (await kit.locator('.design-scrollbars [role="scrollbar"]').count()) > 0)
    await page.keyboard.down('Control')
    for (let turn = 0; turn < 12; turn += 1) await page.mouse.wheel(0, 120)
    await page.keyboard.up('Control')
    await says('and none does while every page is seen', () => kit.locator('.design-scrollbars [role="scrollbar"]').count(), 0)
  },
  { design: await newDesign(), generate: true },
)
