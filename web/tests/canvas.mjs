// What the hand does on the canvas: node tests/canvas.mjs [chromium|webkit]. Layers are chosen, moved, copied,
// sized, turned, drawn, grouped and put in another order; each is one step to undo.
import { picture, withEditor } from './editor.mjs'

/** A page with a red square, a blue one beside it, and a row of two. */
const DESIGN = [
  { command: 'page.insert', params: { width: 1000, height: 1000, name: 'Test', fill: { color: { rgb: '#FFFFFF' } } } },
]
const near = (value, wanted, by = 3) => Math.abs(value - wanted) <= by

await withEditor(async ({ page, kit, canvas, agent, inspect, at, press, drag, until, says, step, undo, shot, mod }) => {
  const [{ id: parent }] = await agent(DESIGN)
  const ON = 3
  const [red, blue, row] = await agent([
    { command: 'shape.add', params: { parent, name: 'Red', frame: { x: 100, y: 100, width: 200, height: 200 }, fill: { color: { rgb: '#FF0000' } } } },
    { command: 'shape.add', params: { parent, name: 'Blue', frame: { x: 500, y: 100, width: 200, height: 200 }, fill: { color: { rgb: '#0000FF' } } } },
    { command: 'frame.add', params: { parent, name: 'Row', frame: { x: 100, y: 700 }, layout: { direction: 'horizontal', gap: 20 } } },
  ])
  const [one, two] = await agent(['One', 'Two'].map((name) => ({ command: 'shape.add', params: { parent: row.id, name, frame: { width: 150, height: 150 }, fill: { color: { rgb: '#00AA00' } } } })))
  const frame = async (id) => (await agent([{ command: 'layer.get', params: { id } }]))[0].frame
  const read = async (id) => (await agent([{ command: 'layer.get', params: { id } }]))[0]
  const count = async () => (await inspect()).pages[ON].layers.length
  const marked = () => kit.locator('.design-marks [data-chosen]').evaluateAll((all) => all.map((mark) => mark.dataset.chosen))

  // The strip shows the new page; a press on it brings the canvas there.
  await until(() => kit.getByTestId('design-page-thumb').count(), 4)
  await kit.getByTestId('design-page-thumb').nth(ON).click()
  await canvas.focus()
  await page.keyboard.press(`${mod}+0`)
  await page.waitForTimeout(100)

  await press(200, 200, { on: ON })
  await says('a press chooses', marked, [red.id])
  await press(600, 200, { on: ON, key: 'Shift' })
  await says('Shift adds', marked, [red.id, blue.id])
  await press(900, 500, { on: ON })
  await says('a press beside them lets go', marked, [])

  await drag([200, 200], [240, 480], { on: ON })
  let box = await frame(red.id)
  step('a drag moves', near(box.x, 140, 8) && near(box.y, 380, 8), JSON.stringify(box))
  await undo()
  await says('as one step', async () => (await frame(red.id)).y, 100)

  // Drawn to the line of the other's top while it is near.
  await agent([{ command: 'layer.set', params: { ids: [red.id], frame: { y: 400 } } }])
  await drag([200, 500], [200, 202], { on: ON })
  await says('it snaps to its neighbour', async () => (await frame(red.id)).y, 100)

  await drag([200, 200], [200, 500], { on: ON, keep: true })
  await page.keyboard.press('Escape')
  await page.mouse.up()
  await says('Escape gives a drag up', async () => (await frame(red.id)).y, 100)

  const before = await count()
  await drag([200, 200], [200, 520], { on: ON, key: 'Alt' })
  await says('Alt drags a copy', count, before + 1)
  step('the original stays', (await frame(red.id)).y === 100)
  await undo()
  await says('the copy is one step', count, before)

  await press(200, 200, { on: ON })
  await drag([300, 300], [400, 350], { on: ON })
  box = await frame(red.id)
  step('a corner sizes both sides', near(box.width, 300, 8) && near(box.height, 250, 8) && box.x === 100 && box.y === 100, JSON.stringify(box))
  await undo()
  await says('sizing is one step', async () => (await frame(red.id)).width, 200)

  await press(200, 200, { on: ON })
  const turner = await kit.locator('[data-handle="turn"]').boundingBox()
  const middle = await at(200, 200, ON)
  await page.mouse.move(turner.x + turner.width / 2, turner.y + turner.height / 2)
  await page.mouse.down()
  const far = middle.y - turner.y
  await page.mouse.move(middle.x + far, middle.y, { steps: 6 })
  await page.mouse.up()
  await says('the handle above turns', async () => (await read(red.id)).rotation, 90)
  await undo()

  // In a row a drag changes the order.
  await press(170, 775, { on: ON, key: mod })
  await says('Cmd picks in a frame', marked, [one.id])
  await drag([170, 775], [400, 775], { on: ON })
  await says('a drag in a row changes the order', async () => (await inspect()).pages[ON].layers.find(({ id }) => id === row.id).layers.map(({ id }) => id), [two.id, one.id])
  await undo()

  await press(900, 500, { on: ON })
  await drag([60, 60], [760, 330], { on: ON })
  await says('a box chooses what it touches', marked, [red.id, blue.id])
  await page.keyboard.press(`${mod}+g`)
  await says('Cmd+G groups', async () => (await inspect()).pages[ON].layers.map(({ kind }) => kind).sort(), ['frame', 'group'])
  await page.keyboard.press(`${mod}+Shift+g`)
  await says('and takes apart again', async () => (await inspect()).pages[ON].layers.length, 3)

  await press(200, 200, { on: ON })
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('Shift+ArrowRight')
  await says('arrows move by 1 and 10', async () => (await frame(red.id)).x, 111)
  await undo()
  await says('one after another they are one step', async () => (await frame(red.id)).x, 100)

  await page.keyboard.press(`${mod}+d`)
  await says('Cmd+D copies', count, 4)
  await page.keyboard.press('Delete')
  await says('Delete takes away', count, 3)

  await kit.locator('[data-kit-ui-id="tool:shape.rect"]').first().click()
  await drag([350, 400], [450, 600], { on: ON })
  await says('a shape is drawn', count, 4)
  const drawn = (await inspect()).pages[ON].layers.at(-1)
  step('where the hand went', drawn.kind === 'shape' && near(drawn.frame.x, 350) && near(drawn.frame.height, 200), JSON.stringify(drawn.frame))

  // A picture dropped on the page lies where it was let go of.
  const data = await picture(page, 300, 200, '#FFAA00')
  const spot = await at(800, 500, ON)
  const drop = (base, name, type) => canvas.evaluate(
    (element, [base, name, kind, x, y]) => {
      const bytes = Uint8Array.from(atob(base), (letter) => letter.charCodeAt(0))
      const files = new DataTransfer()
      files.items.add(new File([bytes], name, { type: kind }))
      const box = element.getBoundingClientRect()
      const frameBox = window.frameElement?.getBoundingClientRect() ?? { left: 0, top: 0 }
      for (const type of ['dragover', 'drop']) element.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: files, clientX: x - frameBox.left, clientY: y - frameBox.top }))
      return box.left
    },
    [base, name, type, spot.x, spot.y],
  )
  await drop(data, 'Sun.png', 'image/png')
  await says('a dropped picture is added', async () => (await inspect()).pages[ON].layers.at(-1).name, 'Sun')
  const image = (await inspect()).pages[ON].layers.at(-1)
  step('at its size, where it was let go of', near(image.frame.width, 300) && near(image.frame.x + 150, 800, 5), JSON.stringify(image.frame))

  // A drawing comes as layers that can be changed, a document as pages of its own.
  const drawing = '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect width="80" height="100" fill="#C8102E"/><circle cx="150" cy="50" r="50" fill="#005BBB"/></svg>'
  await drop(Buffer.from(drawing).toString('base64'), 'Mark.svg', 'image/svg+xml')
  await says('a dropped drawing is added', async () => (await inspect()).pages[ON].layers.at(-1).name, 'Mark')
  const mark = (await inspect()).pages[ON].layers.at(-1)
  step('as its shapes, where it was let go of', mark.kind === 'group' && mark.layers.length === 2 && near(mark.frame.x + 100, 800, 5) && near(mark.frame.width, 200), JSON.stringify(mark.frame))
  await undo()
  await says('in one step', async () => (await inspect()).pages[ON].layers.at(-1).name, 'Sun')

  const zoom = Number(await canvas.getAttribute('data-zoom'))
  await page.mouse.move(spot.x, spot.y)
  await page.keyboard.down('Control')
  await page.mouse.wheel(0, -40)
  await page.keyboard.up('Control')
  const [larger, there] = [Number(await canvas.getAttribute('data-zoom')), await at(800, 500, ON)]
  step('Ctrl and the wheel zoom about the pointer', larger > zoom && near(there.x, spot.x, 1) && near(there.y, spot.y, 1), `${zoom} to ${larger}`)
  await shot('canvas')
})
