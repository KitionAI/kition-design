// The bottom toolbar in a narrow canvas:
// node tests/hand/toolbar.mjs [chromium|webkit]
// The editor's frame is as wide as Kition gives it: 1164 px in the default window, 924 px in the
// smallest window and 756 px in the default window with AI Chat open (a canvas of 628, 388 and
// 220 px). Every button of the toolbar is inside the canvas and is what a press at its centre
// hits, so neither the canvas's edges nor the help button take it; where the canvas holds the
// toolbar's one line, it stays one line. Prints PASS or FAIL per step.
import { openHand } from './harness.mjs'

const which = process.argv[2] ?? 'chromium'
const { page, kit, designKit, inspect, run, step, until, part, finish, settle } = await openHand('hand-toolbar', which)
const by = (id) => kit.getByTestId('design-' + id)

/** The toolbar's box, the canvas cell's, and the buttons a press at their centre does not reach. */
const toolbar = () => designKit(() => {
  const pill = document.querySelector('[data-testid="design-toolbar"]')
  const cell = document.querySelector('.design-canvas-cell').getBoundingClientRect()
  const box = pill.getBoundingClientRect()
  const buttons = [...pill.querySelectorAll('button')]
  const unreachable = buttons.filter((button) => {
    const r = button.getBoundingClientRect()
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)
    return r.left < cell.left || r.right > cell.right || !(hit && button.contains(hit))
  }).map((button) => button.getAttribute('aria-label'))
  return { width: box.width, height: box.height, canvas: cell.width, buttons: buttons.length, unreachable }
})
const resize = async (width) => {
  await page.setViewportSize({ width, height: 900 })
  await settle(400)
}
const reachable = async (name, buttons) => {
  const now = await toolbar()
  step(`${name}: every toolbar button can be pressed`, now.buttons >= buttons && now.unreachable.length === 0, `canvas ${now.canvas}, ${now.buttons} buttons, not reachable: ${now.unreachable.join(', ') || 'none'}`)
}

try {
  await part('default window', async () => {
    await resize(1164)
    await reachable('1164 px', 17)
    const now = await toolbar()
    step('1164 px: the toolbar is one line', now.width === 554 && now.height === 48, `${now.width} x ${now.height}`)
  })

  await part('either side of the wrap', async () => {
    // Canvases of 610 and 608 px: the narrowest one-line toolbar and the widest wrapped one.
    await resize(1146)
    await reachable('1146 px', 17)
    await resize(1144)
    await reachable('1144 px', 17)
  })

  await part('smallest window', async () => {
    await resize(924)
    await reachable('924 px', 17)
  })

  await part('default window with AI Chat', async () => {
    await resize(756)
    await reachable('756 px', 17)
    // Real presses on the tools that were outside the canvas.
    await by('tool-frame').click({ timeout: 5000 })
    step('756 px: the Frame tool is picked', await until(async () => (await inspect()).tool === 'frame'))
    await by('tool-move').click({ timeout: 5000 })
    step('756 px: the Move tool is picked', await until(async () => (await inspect()).tool === 'move'))
    await by('mode-inspect').click({ timeout: 5000 })
    step('756 px: Inspect opens Dev Mode', await until(async () => (await by('mode-inspect').getAttribute('aria-pressed')) === 'true'))
    await by('mode-design').click({ timeout: 5000 })
    await by('caret-shape').click({ timeout: 5000 })
    await by('flyout-tool-ellipse').click({ timeout: 5000 })
    step('756 px: a flyout tool is picked', await until(async () => (await inspect()).tool === 'ellipse'))
    await by('tool-move').click({ timeout: 5000 })
    await by('actions').click({ timeout: 5000 })
    const palette = await by('actions-palette').boundingBox({ timeout: 5000 })
    step('756 px: the Actions palette keeps its width, inside the frame', palette.width === 556 && palette.x >= 0 && palette.x + palette.width <= 756 && palette.y >= 0, JSON.stringify(palette))
    await page.keyboard.press('Escape')
  })

  await part('the other pills', async () => {
    const { page: pageId } = await inspect()
    const { id } = await run('node.add', { kind: 'rectangle', parent: pageId, name: 'Narrow', x: 0, y: 0, width: 100, height: 100 })
    await run('select.set', { ids: [id] })
    await run('vector.edit.begin', {})
    step('vector edit mode starts', await until(async () => Boolean((await inspect()).vectorEdit)))
    await settle()
    await reachable('756 px, vector edit', 2)
    await run('vector.edit.end', {})
    await by('caret-pen').click({ timeout: 5000 })
    await by('flyout-tool-shapeBuilder').click({ timeout: 5000 })
    step('the shape builder starts', await until(async () => (await by('builder-done').count()) === 1))
    await settle()
    await reachable('756 px, shape builder', 3)
  })
  await finish()
} catch (error) {
  await finish(error)
}
