// What the editor's browser tests share: the editor on its sample design through the development host, a
// count of failures, and places on the pages. Run a test with no HTTP proxy set: the dev server is on loopback.
import { mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, webkit } from 'playwright'
import { createServer } from 'vite'

const manifest = JSON.parse(readFileSync(new URL('../../kit.json', import.meta.url), 'utf8'))
/** As in `src/canvas/viewport.ts`. */
const GAP = 96

/** A value as text, the members of its objects in the order of their names. */
const told = (value) => JSON.stringify(value, (_, one) => (one && typeof one === 'object' && !Array.isArray(one) ? Object.fromEntries(Object.entries(one).sort(([a], [b]) => (a < b ? -1 : 1))) : one))

/** A new design's file, as the engine makes it. */
export async function newDesign() {
  const engine = new URL('../public/engine/', import.meta.url)
  const { default: init, DesignDocument } = await import(new URL('kition_design_kit.js', engine).href)
  await init({ module_or_path: readFileSync(new URL('kition_design_kit_bg.wasm', engine)) })
  return DesignDocument.create('Sample.kdesign', 1080, 1440).save()
}

/** A picture of one colour, as a PNG file: `width` × `height` pixels, made in the page. */
export const picture = (page, width, height, colour) =>
  page.evaluate(
    ([w, h, fill]) => {
      const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h })
      const context = canvas.getContext('2d')
      context.fillStyle = fill
      context.fillRect(0, 0, w, h)
      return canvas.toDataURL('image/png').split(',')[1]
    },
    [width, height, colour],
  )

/**
 * Runs `test` on the open editor in the browser the command line names, and ends the process with what it
 * found. `design` is a file to open in place of the sample; with `generate` the host has a model, which answers
 * what the test scripts (`window.devHost.scriptGenerate`).
 */
export async function withEditor(test, { locale = 'en-US', design, generate = false } = {}) {
  const which = process.argv[2] === 'webkit' ? 'webkit' : 'chromium'
  const server = await createServer({ configFile: new URL('../vite.config.ts', import.meta.url).pathname, server: { port: 0, host: '127.0.0.1' }, logLevel: 'error' })
  await server.listen()
  const browser = await (which === 'webkit' ? webkit : chromium).launch()
  let failures = 0
  const step = (name, ok, detail = '') => {
    if (!ok) failures += 1
    console.log(`${ok ? 'PASS' : 'FAIL'} ${manifest.id} ${name}${detail ? ` - ${detail}` : ''}`)
  }
  const errors = []
  let page
  const shot = async (name) => {
    if (!process.env.DESIGN_SHOTS) return
    mkdirSync(process.env.DESIGN_SHOTS, { recursive: true })
    await page.locator('#kit').screenshot({ path: join(process.env.DESIGN_SHOTS, `design-${name}-${which}.png`) })
  }
  try {
    page = await (await browser.newContext({ viewport: { width: 1360, height: 860 }, deviceScaleFactor: process.env.DESIGN_SHOTS ? 2 : 1 })).newPage()
    page.setDefaultTimeout(10000)
    page.on('pageerror', (error) => errors.push(error.message))
    if (design) await page.route('**/sample/Sample.kdesign', (route) => route.fulfill({ body: Buffer.from(design), contentType: 'application/octet-stream' }))
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/dev.html?locale=${locale}${generate ? '&generate=1' : ''}`)
    const kit = await (await page.waitForSelector('#kit')).contentFrame()
    await kit.locator('.kui-app[data-ready]').first().waitFor({ state: 'attached', timeout: 60000 })
    await kit.locator('.design-page [data-drawn="true"]').first().waitFor({ state: 'attached', timeout: 60000 })
    const canvas = kit.getByTestId('design-canvas')
    // A design opens with its page alone: the tests look at the list of layers and at all the settings too.
    if (!(await kit.getByTestId('design-start').count())) {
      await kit.getByTestId('design-tab-layers').click()
      await kit.getByTestId('design-bar-more').click()
    }
    // The editor takes Cmd on a Mac by `navigator.platform`, which Playwright's WebKit answers with on any machine;
    // `ControlOrMeta` goes by the machine the test runs on.
    const mod = (await page.evaluate(() => /Mac|iPhone|iPad/i.test(navigator.platform))) ? 'Meta' : 'Control'

    /** Commands an agent runs in the open design. What each answered. */
    const agent = (steps) => page.evaluate(async (all) => (await window.devHost.connection().ai.run(all, false)).completed.map((one) => one.result), steps)
    /** The design as it is now. */
    const inspect = async () => (await page.evaluate(() => window.devHost.connection().ai.inspect())).details
    /** All the layers among these and in them. */
    const every = (layers) => layers.flatMap((layer) => [layer, ...every(layer.layers ?? [])])
    /** The layer of this name on a page, the first page without one. */
    const layer = async (name, on = 0) => every((await inspect()).pages[on].layers).find((one) => one.name === name)

    /** A point of a page, by the page's place among them, on the screen. */
    const at = async (x, y, on = 0) => {
      const [box, port, { pages }] = [await canvas.boundingBox(), await canvas.evaluate((element) => ({ ...element.dataset })), await inspect()]
      const left = pages.slice(0, on).reduce((sum, { size }) => sum + size.width + GAP, 0)
      return { x: box.x + (left + x - Number(port.x)) * Number(port.zoom), y: box.y + (y - Number(port.y)) * Number(port.zoom) }
    }
    const press = async (x, y, { on = 0, key, clicks = 1 } = {}) => {
      const point = await at(x, y, on)
      if (key) await page.keyboard.down(key)
      await page.mouse.click(point.x, point.y, { clickCount: clicks })
      if (key) await page.keyboard.up(key)
    }
    /** Drags from one point of a page to another; `keep` leaves the button down. */
    const drag = async (from, to, { on = 0, key, keep = false } = {}) => {
      const [one, other] = [await at(...from, on), await at(...to, on)]
      await page.mouse.move(one.x, one.y)
      if (key) await page.keyboard.down(key)
      await page.mouse.down()
      await page.mouse.move((one.x + other.x) / 2, (one.y + other.y) / 2, { steps: 4 })
      await page.mouse.move(other.x, other.y, { steps: 4 })
      if (keep) return
      await page.mouse.up()
      if (key) await page.keyboard.up(key)
    }
    /** Waits until `read` answers `wanted`; what it answered last. */
    const until = async (read, wanted) => {
      let answer
      for (let tries = 0; tries < 80; tries += 1) {
        answer = await read()
        if (told(answer) === told(wanted)) break
        await page.waitForTimeout(50)
      }
      return answer
    }
    const says = async (name, read, wanted) => {
      const [said, right] = [told(await until(read, wanted)), told(wanted)]
      step(name, said === right, said === right ? said : `${said}, not ${right}`)
    }
    /** The names of the chosen layers, in the design's order. */
    const chosen = () => kit.locator('[data-testid="design-layer"][aria-selected="true"]').evaluateAll((rows) => rows.map((row) => row.dataset.layer))
    const undo = () => page.keyboard.press(`${mod}+z`)
    await test({ page, kit, canvas, agent, inspect, every, layer, at, press, drag, until, says, step, chosen, undo, shot, which, mod })
  } catch (error) {
    step('ran to its end', false, error.stack ?? error.message)
    if (page) await shot('failed').catch(() => undefined)
  } finally {
    step('no page errors', errors.length === 0, errors.join(' | '))
    await browser.close()
    await server.close()
  }
  console.log(`${which}: ${failures ? `${failures} failed` : 'all passed'}`)
  process.exit(failures ? 1 : 0)
}
