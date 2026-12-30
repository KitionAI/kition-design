// A finished design without drawing one, by hand: node tests/make.mjs [chromium|webkit]. A ready design and a logo
// are picked; an agent makes and changes the page with the commands the panels use; the look and the arrangement
// change under the same words; and words are taken hold of where they are.
import { newDesign, withEditor } from './editor.mjs'

const WORDS = { title: 'Read a\nThick Book', kicker: 'Corner Books', subtitle: 'Bring the one you are in', details: ['Saturday 15:00', 'Second floor'], action: 'Come by' }

await withEditor(
  async ({ page, kit, canvas, agent, inspect, every, at, says, step, undo, shot }) => {
    const texts = async (on = 0) => every((await inspect()).pages[on]?.layers ?? []).flatMap(({ text }) => (text ? [text] : []))
    const pages = async () => (await inspect()).pages.length
    const colors = async () => (await inspect()).swatches.map(({ color }) => color.rgb)
    const tab = async (side) => {
      const button = kit.getByTestId(`design-tab-${side}`)
      if ((await button.getAttribute('aria-pressed')) !== 'true') await button.click()
    }
    const card = (testId, nth) => kit.locator(`[data-testid="${testId}"][data-drawn="true"]`).nth(nth)
    const ready = (name) => kit.locator(`[data-testid="design-ready"][aria-label="${name}"]`)
    const flat = (all) => all.map((text) => text.replace(/\s+/g, ' ')).toSorted()

    // The host has a model, and still the editor has no AI of its own: that is the agent's.
    const asks = () => kit.locator('[data-testid^="design-ai"], [data-testid="design-tab-ai"], [data-testid^="design-draw-"], [data-testid^="design-rewrite"]').count()
    await kit.getByTestId('design-start').waitFor()
    await says('the start asks no model', asks, 0)

    // A ready design is picked; nothing is on the page before.
    await card('design-ready', 3).waitFor()
    step('the page is still empty', !(await inspect()).pages[0].layers?.length)
    await shot('ready')
    await ready('Tie a bunch of spring').click()
    await says('the one that is picked is on the page', async () => flat(await texts()), ['Book a seat', 'Flower class', 'One afternoon, one bouquet of your own', 'Saturday 15 March, 14:00', 'The Glasshouse, 12 seats', 'Tie a bunch of spring'])
    await tab('ready')
    await ready('One thick book, slowly').click()
    await says('another one takes its place', async () => [await pages(), flat(await texts()).includes('One thick book, slowly')], [1, true])
    await tab('pictures')
    await says('pictures are added, not asked for', async () => [await kit.getByTestId('design-pictures-add').count(), await asks()], [1, 0])

    // An agent makes the page and changes it, and the editor shows it.
    const { id } = (await inspect()).pages[0]
    const compose = (more = {}) => agent([{ command: 'page.compose', params: { id, arrangement: 'loud', look: 'signal', words: WORDS, recolor: true, language: 'en', ...more } }])
    // A page that was changed is never replaced: what is made again takes its place once the change is undone.
    const takeBack = (changes) => agent(Array.from({ length: changes }, () => ({ command: 'edit.undo', params: {} })))
    await compose()
    await says('an agent makes the page', async () => (await texts()).includes(WORDS.title), true)
    const [before, wore] = [await texts(), await colors()]
    const heading = async () => every((await inspect()).pages[0].layers).filter(({ name }) => name === 'Title')[0]
    await agent([
      { command: 'text.set', params: { id: (await heading()).id, text: 'Read On', fit: true } },
      { command: 'page.recolor', params: { id, look: 'night', language: 'en' } },
    ])
    await says('other words and colors', async () => [(await texts()).includes('Read On'), (await colors()).join() !== wore.join()], [true, true])
    // Colors no look has, with the words as they are, and arranged another way too.
    const blue = { paper: '#EAF3FB', ink: '#0E2A47', main: '#1565C0', accent: '#4FA3E0', soft: '#CFE3F5' }
    const own = Object.fromEntries(Object.entries(blue).map(([paint, rgb]) => [paint, { rgb }]))
    const wears = async () => [(await colors())[0], (await colors())[2]]
    await takeBack(2)
    await compose()
    await agent([{ command: 'page.recolor', params: { id, colors: own, language: 'en' } }])
    await says('all in blue: its colors, and the same words', async () => [await wears(), await texts()], [[blue.paper, blue.main], before])
    await compose({ arrangement: 'bands', colors: own })
    await says('in blue, and laid out another way: its colors', wears, [blue.paper, blue.main])
    // Larger letters stay on the page.
    await compose()
    await says('it is as before', async () => [await texts(), await colors()], [before, wore])
    const { id: titled, fontSize: size } = await heading()
    await agent([{ command: 'text.set', params: { id: titled, fontSize: Math.round(size * 1.8), fit: true } }])
    await says('the title is larger', async () => (await heading()).fontSize > size, true)
    step('and on the page', (await heading()).frame.width <= 1080 && !(await inspect()).pages[0].layers.some(({ frame }) => frame.x + frame.width > 1081 && frame.x > 0))
    await takeBack(1)
    await compose()
    await says('and as before again', async () => [await texts(), (await heading()).fontSize], [before, size])

    // A press on words means the words, not the column they are set in.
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
    await says('and the bar over them asks no model', async () => [await kit.getByTestId('design-bar-bold').count(), await asks()], [1, 0])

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
    await tab('things')
    await kit.getByTestId('design-add-shape.ellipse').click()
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
