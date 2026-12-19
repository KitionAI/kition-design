// Comments by hand (comments-by-hand-1216, rules H1-H10): a person selects something in the sample
// design and comments on exactly that, with the real mouse and keyboard, through the development
// host. Commands and queries only read the state back for a check (`comment.list`, `node`,
// inspect); the view is set up through the canvas handle, as the other hand tests do.
//
//   node tests/comments-by-hand.mjs <chromium|webkit> [--record <dir>]
//
// Without --record it is a test: every check must pass (exit status 1 otherwise). With --record it
// goes on after a failed check, takes a PNG of the 1440x900 page after each step into <dir> and
// writes <dir>/result.json. A check that needs what the installed @kition/sdk lacks is skipped and
// says so. Needs the engine built into public/ (pnpm engine).
import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { chromium, webkit } from 'playwright'
import { createServer } from 'vite'

const which = process.argv[2] ?? 'chromium'
const at = process.argv.indexOf('--record')
const record = at > 0 ? resolve(process.argv[at + 1] ?? 'test-results/comments-by-hand') : null
if (record) mkdirSync(record, { recursive: true })
const commit = (() => {
  if (process.env.KIT_COMMIT) return process.env.KIT_COMMIT
  try {
    return execFileSync('git', ['rev-parse', 'HEAD'], { cwd: fileURLToPath(new URL('..', import.meta.url)), encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()
  } catch {
    return 'unknown'
  }
})()
/** Whether the installed @kition/sdk has the shared button beside a selection (adopted after its release). */
const sdkSelectionButton = (() => {
  try {
    const types = readFileSync(fileURLToPath(new URL('../node_modules/@kition/sdk/dist/types/kit-editor/src/index.d.ts', import.meta.url)), 'utf8')
    return /CommentSelectionButton/.test(types)
  } catch {
    return false
  }
})()

const server = await createServer({ configFile: fileURLToPath(new URL('../vite.config.ts', import.meta.url)), server: { port: 0, host: '127.0.0.1' }, logLevel: 'error' })
await server.listen()
const origin = `http://127.0.0.1:${server.httpServer.address().port}`
const browser = await (which === 'webkit' ? webkit : chromium).launch()
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
page.setDefaultTimeout(15000)
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
const kit = page.frameLocator('#kit')
const frame = () => page.frames().find((f) => f !== page.mainFrame())
const dk = (body, arg) => frame().evaluate(body, arg)

/** A failed check: the step ends with this note (in a test, the run fails). */
class Check extends Error {
  constructor(note, status = 'fail') {
    super(note)
    this.status = status
  }
}
const check = (ok, note, status = 'fail') => {
  if (!ok) throw new Check(note, status)
}
const steps = []
let current = null
/**
 * With --record, a picture of this moment of the step, `<id>-<what>.png`, taken when what the step
 * claims is on screen; `main`: the step's picture (its `shot`).
 */
async function snap(what, main = false) {
  if (!record || !current) return
  // What the step opened has finished appearing (a popover fades in).
  await page.waitForTimeout(450)
  const name = `${current.id}-${what}.png`
  await page.screenshot({ path: join(record, name) }).catch(() => undefined)
  if (main) current.shot = name
}
/** Runs one step; a failed check ends it (and, without --record, the run at the end). */
async function step(id, rule, title, run) {
  let status = 'pass'
  let note
  current = { id, shot: null }
  try {
    await run()
  } catch (error) {
    status = error instanceof Check ? error.status : 'fail'
    note = error instanceof Check ? error.message : `error: ${String(error?.message ?? error).split('\n')[0]}`
  }
  // No step ends with an error shown to the person ("The command failed").
  const failedToast = kit.locator('.kui-toast[data-level="error"]')
  if (status === 'pass' && (await visible(failedToast))) {
    status = 'fail'
    note = `an error shows: ${(await failedToast.first().textContent())?.trim()}`
  }
  let shot = current.shot
  if (record && !shot) {
    shot = `${id}.png`
    await page.waitForTimeout(450)
    await page.screenshot({ path: join(record, shot) }).catch(() => undefined)
  }
  current = null
  steps.push({ id, rule, title, status, ...(note ? { note } : {}), ...(record ? { shot } : {}) })
  console.log(`${status.toUpperCase()} ${which} ${id}${note ? ` - ${note}` : ''}`)
}

const until = async (test, tries = 60) => {
  for (let i = 0; i < tries; i += 1) {
    if (await test().catch(() => false)) return true
    await page.waitForTimeout(100)
  }
  return false
}
const visible = async (locator) => (await locator.count()) > 0 && (await locator.first().isVisible())
/** A locator's screen box, or null at once when it is not there (no waiting). */
const boxOf = async (locator) => ((await visible(locator)) ? locator.first().boundingBox() : null)
const near = (a, b, by) => Math.abs(a - b) <= by
const overlaps = (a, b) => a && b && a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height

const inspect = () => dk(() => window.designKit.inspect)
const query = (name, params = {}) => dk(([name, params]) => window.designKit.query(name, params), [name, params])
const node = (id) => query('node', { id })
/** The threads as `comment.list` reads them, every page. */
const threads = async () => (await dk(() => window.designKit.run('comment.list', { page: 'all' })))?.threads ?? []
const threadOf = async (id) => (await threads()).find((t) => t.id === id)
/** A page point (the engine's page coordinates) on the browser page. */
const toPage = async (x, y) => {
  const surface = await kit.getByTestId('kit-canvas-surface').boundingBox()
  const [v, area] = await dk(() => [window.designKit.canvas.current.view(), window.designKit.inspect.area])
  return { x: surface.x + (x - area.x - v.x) * v.zoom, y: surface.y + (y - area.y - v.y) * v.zoom }
}
/** A browser page point as a page point. */
const toDoc = async (px, py) => {
  const surface = await kit.getByTestId('kit-canvas-surface').boundingBox()
  const [v, area] = await dk(() => [window.designKit.canvas.current.view(), window.designKit.inspect.area])
  return { x: (px - surface.x) / v.zoom + v.x + area.x, y: (py - surface.y) / v.zoom + v.y + area.y }
}
/** A layer's box on the browser page. */
const screenBox = async (id) => {
  const a = (await node(id)).area
  const p = await toPage(a.x, a.y)
  const q = await toPage(a.x + a.width, a.y + a.height)
  return { x: p.x, y: p.y, width: q.x - p.x, height: q.y - p.y }
}
/** Setup, not a gesture: the view at `zoom` with page point (`x`, `y`) at the canvas's centre. */
async function viewAt(zoom, x, y) {
  await dk(([zoom, x, y]) => {
    const handle = window.designKit.canvas.current
    const area = window.designKit.inspect.area
    handle.zoomTo(zoom)
    const v = handle.view()
    handle.panTo(x - area.x - v.width / zoom / 2, y - area.y - v.height / zoom / 2)
  }, [zoom, x, y])
  await page.waitForTimeout(500)
}
const settle = async (min = 200) => {
  await page.waitForTimeout(min)
  let last = ''
  for (let i = 0; i < 30; i += 1) {
    const now = await dk(() => {
      const i = window.designKit.inspect
      return JSON.stringify([i.selection, i.tool, i.undo, i.editing, i.textEdit, i.page])
    }).catch(() => '')
    if (now === last) return
    last = now
    await page.waitForTimeout(150)
  }
}

const panel = kit.getByTestId('design-comments-panel')
const composer = kit.getByTestId('design-comments-panel-composer-input')
const newThread = kit.getByTestId('design-comments-panel-new-thread')
const pinOf = (thread) => kit.getByTestId(`design-comment-pin-${thread}`)
const markerOf = (thread) => kit.getByTestId(`design-comment-marker-${thread}`)
const threadBeside = kit.getByTestId('design-comment-thread')
const pending = kit.getByTestId('design-comment-pending')
const place = kit.getByTestId('design-comment-place')
const menu = kit.getByTestId('design-context-menu')
let mac = true
/** New Comment's key: the frame's Cmd/Ctrl+Alt+M on every platform. */
const newCommentKey = () => (mac ? 'Meta+Alt+KeyM' : 'Control+Alt+KeyM')

/** The comments panel shown (true) or hidden (false), by its top bar button. */
async function showPanel(shown) {
  if ((await visible(panel)) === shown) return
  const button = kit.getByTestId('design-comments')
  if (!(await visible(button))) return
  await button.click()
  await until(async () => (await visible(panel)) === shown, 30)
}
async function openDocument(role) {
  // `kdm-state=1`: the development host keeps each document's KDM state, as a real host does; a
  // commenter's comments live there alone (a read-only document's file is never written).
  const search = new URLSearchParams({ locale: 'en-US', 'kdm-state': '1', ...(role ? { role } : {}) })
  if (page.url().startsWith(origin)) {
    await page.evaluate(async (s) => {
      history.replaceState(null, '', `${location.pathname}?${s}`)
      await window.devHost.reload()
    }, search.toString())
  } else {
    await page.goto(`${origin}/dev.html?${search}`)
  }
  await page.waitForFunction(() => document.getElementById('status')?.textContent?.includes(' open in '), null, { timeout: 90000 })
  await until(async () => (await dk(() => Boolean(window.designKit?.canvas.current?.view() && window.designKit.inspect.page))) === true, 300)
  await until(async () => (await dk(() => window.designKit.tools.tools.length)) >= 0, 100)
  await page.waitForTimeout(800)
  mac = await dk(() => /Mac|iPhone|iPad/i.test(navigator.platform))
}
/** The sample's text layers: the paragraph under the title (about), and the title; found by their words once. */
let found = null
async function sampleTexts() {
  if (found) {
    for (const t of Object.values(found)) if (!(await node(t.id).catch(() => null))) throw new Check(`the sample's layer ${t.id} is not there`)
    return found
  }
  const layers = await query('layers', { all: true })
  const texts = []
  const walk = (rows, parent) => {
    for (const row of rows) {
      if (row.kind === 'text') texts.push({ id: row.id, name: row.name, parent })
      if (row.children) walk(row.children, row.id)
    }
  }
  walk(layers.rows, null)
  const withText = []
  for (const t of texts) withText.push({ ...t, characters: (await node(t.id)).characters ?? '' })
  const about = withText.find((t) => t.characters.startsWith('A golden-larch classic'))
  const title = withText.find((t) => t.characters === 'Larch Valley Loop')
  if (!about || !title) throw new Check(`the sample has not its texts: ${JSON.stringify(withText.slice(0, 6))}`)
  found = { about, title }
  return found
}
/** The view on a layer at 150 %. */
async function showLayer(id) {
  const a = (await node(id)).area
  await viewAt(1.5, a.x + a.width / 2 + 60, a.y + a.height / 2)
}
/** The selected characters of the text being edited (once the drag has settled), or null. */
async function selectedText() {
  let te = (await inspect()).textEdit
  for (let i = 0; i < 20; i += 1) {
    await page.waitForTimeout(120)
    const now = (await inspect()).textEdit
    if (JSON.stringify(now) === JSON.stringify(te)) break
    te = now
  }
  if (!te || te.anchor === te.caret) return null
  const chars = [...((await node(te.id)).characters ?? '')]
  const [from, to] = [Math.min(te.anchor, te.caret), Math.max(te.anchor, te.caret)]
  return { id: te.id, from, to, quote: chars.slice(from, to).join('') }
}
/** Selects layer `id` with a Cmd/Ctrl+click (the deepest layer under the pointer) on its middle. */
async function selectLayer(id) {
  const box = await screenBox(id)
  const mod = mac ? 'Meta' : 'Control'
  await page.keyboard.down(mod)
  await page.mouse.click(box.x + box.width / 2, box.y + Math.min(box.height / 2, 12))
  await page.keyboard.up(mod)
  return until(async () => JSON.stringify((await inspect()).selection) === JSON.stringify([id]), 30)
}
/** Selects text layer `id`, double-clicks into its words and drags over its first line from `from` to `to` pixels in. */
async function dragText(id, from, to) {
  const a = (await node(id)).area
  const y = a.y + 10
  const start = await toPage(a.x + from, y)
  const end = await toPage(a.x + to, y)
  await selectLayer(id)
  await page.mouse.dblclick(start.x + 30, start.y)
  if (!(await until(async () => (await inspect()).editing === 'text', 20))) {
    console.log(`  NOTE ${which} a double-click on the selected text did not start editing: ${JSON.stringify(await inspect().then((i) => ({ editing: i.editing, selection: i.selection })))}`)
    await page.keyboard.press('Enter')
    await until(async () => (await inspect()).editing === 'text', 20)
  }
  // The drag's selection, once the engine has it (not the edit's first state, which may be all of the text).
  await settle()
  const before = JSON.stringify((await inspect()).textEdit)
  await page.mouse.move(start.x, start.y)
  await page.mouse.down()
  await page.mouse.move(end.x, end.y, { steps: 10 })
  await page.mouse.up()
  await until(async () => JSON.stringify((await inspect()).textEdit) !== before, 30)
  return { start, end }
}
/** A point of the canvas on screen with no layer under it (beside the first frame), or null. */
async function blankSpot() {
  const surface = await kit.getByTestId('kit-canvas-surface').boundingBox()
  const frames = (await query('layers')).rows.filter((row) => row.kind === 'frame')
  const mid = await toDoc(surface.x + surface.width / 2, surface.y + surface.height / 2)
  for (const row of frames) {
    const a = (await node(row.id)).area
    for (const x of [a.x + a.width + 20, a.x - 20]) {
      for (const y of [mid.y, a.y + 40, a.y + a.height - 40]) {
        const p = await toPage(x, y)
        if (p.x < surface.x + 10 || p.x > surface.x + surface.width - 10 || p.y < surface.y + 10 || p.y > surface.y + surface.height - 90) continue
        // layersAt takes document pixels: the page point less the area's corner.
        const area = (await inspect()).area
        const hit = await query('layersAt', { x: x - area.x, y: y - area.y }).catch(() => null)
        if (!hit?.layers?.length) return p
      }
    }
  }
  return null
}
/** Leaves text editing and the selection: Escape, then a click on the canvas beside the frames. */
async function selectNothing() {
  if ((await inspect()).editing === 'text') {
    await page.keyboard.press('Escape')
    await settle()
  }
  if (!(await inspect()).selection.length) return
  const spot = await blankSpot()
  if (spot) await page.mouse.click(spot.x, spot.y)
  await until(async () => !(await inspect()).selection.length, 20)
}
/** Selects layer `id` as a person does: a click, then double-clicks into the frames that hold it. */
async function clickLayer(id) {
  const box = await screenBox(id)
  const spot = { x: box.x + box.width / 2, y: box.y + Math.min(box.height / 2, 12) }
  await page.mouse.click(spot.x, spot.y)
  for (let i = 0; i < 3; i += 1) {
    if (await until(async () => JSON.stringify((await inspect()).selection) === JSON.stringify([id]), 8)) return true
    await page.mouse.dblclick(spot.x, spot.y)
  }
  if (await until(async () => JSON.stringify((await inspect()).selection) === JSON.stringify([id]), 10)) return true
  // A read-only design does not go into frames on a double-click: Cmd/Ctrl+click selects the deepest layer.
  await page.keyboard.press('Escape')
  return selectLayer(id)
}
/** Opens the right-click menu at a screen point; answers its New Comment row (or null). */
async function contextRow(x, y) {
  await page.mouse.click(x, y, { button: 'right' })
  await menu.waitFor({ timeout: 3000 }).catch(() => undefined)
  const row = menu.getByRole('menuitem', { name: /^New Comment/ })
  return (await visible(row)) ? row : null
}
const closeMenu = async () => {
  if (await visible(menu)) await page.keyboard.press('Escape')
}
/** Starts a thread from the panel's New. */
async function panelNew() {
  await showPanel(true)
  const start = (await visible(kit.getByTestId('design-comments-panel-new'))) ? kit.getByTestId('design-comments-panel-new') : kit.getByTestId('design-comments-panel-empty-new')
  if (await visible(start)) await start.click()
  return until(async () => visible(composer), 30)
}
/** Cancels an open new thread's field with Escape in it. */
async function cancelNew() {
  if (await visible(composer)) {
    await composer.click()
    await page.keyboard.press('Escape')
  }
  await until(async () => !(await visible(composer)), 20)
}
/** Types a comment in the open field and sends it with Mod+Enter. */
async function send(text) {
  const focused = await composer.evaluate((el) => el === el.ownerDocument.activeElement).catch(() => false)
  if (!focused) await composer.click()
  await page.keyboard.type(text)
  await page.keyboard.press('ControlOrMeta+Enter')
}
async function save() {
  const was = await page.evaluate(() => window.devHost.files.get('Sample.kdesign').version)
  await dk(() => document.querySelector('.kui-app')?.focus())
  await page.keyboard.press('ControlOrMeta+s')
  return until(async () => (await page.evaluate(() => window.devHost.files.get('Sample.kdesign').version)) > was, 60)
}

let texts = null
let selection = null
let posted = null
/** The thread the commenter of step 7 posted. */
let commenters = null
try {
  await openDocument(null)
  texts = await sampleTexts()

  await step('1-select', ['H1'], 'Double-click the paragraph text layer and drag over its first words', async () => {
    await showLayer(texts.about.id)
    await dragText(texts.about.id, 8, 150)
    selection = await selectedText()
    check(selection && selection.id === texts.about.id && selection.quote.trim().length > 3, `no words are selected after the drag: ${JSON.stringify(await inspect().then((i) => i.textEdit))}`)
  })

  await step('2-start', ['H3', 'H4'], 'Right-click the selected words and choose New Comment', async () => {
    check(selection, 'nothing was selected')
    const a = (await node(selection.id)).area
    const spot = await toPage(a.x + 60, a.y + 10)
    const row = await contextRow(spot.x, spot.y)
    await snap('menu')
    if (!row) {
      await closeMenu()
      await panelNew()
      throw new Check('the text menu has no New Comment row (the panel\'s New was used to go on)', 'missing')
    }
    await row.click()
    check(await until(async () => visible(composer), 30), 'no comment field opened')
    const label = newThread.locator('.kui-comment-anchor-label')
    const quote = newThread.locator('.kui-comment-quote')
    await until(async () => visible(label), 30)
    await until(async () => visible(quote), 20)
    await snap('field', true)
    const shownLabel = (await visible(label)) ? await label.textContent() : null
    const shownQuote = (await visible(quote)) ? await quote.textContent() : null
    check(shownLabel === texts.about.name, `the field does not name the layer: ${JSON.stringify(shownLabel)}`)
    check(shownQuote === selection.quote, `the field does not show the quoted words (${JSON.stringify(shownQuote)}, selected ${JSON.stringify(selection.quote)})`)
    check(await until(async () => visible(pending), 20), 'the layer is not marked while the comment is written')
    const mark = await boxOf(pending)
    const corner = await toPage(a.x + a.width, a.y)
    check(mark && near(mark.x, corner.x, 8) && near(mark.y + mark.height, corner.y, 8), `the mark is not at the layer's corner: ${JSON.stringify(mark)} for ${JSON.stringify(corner)}`)
  })

  await step('3-posted', ['H1', 'H5'], 'Type a sentence, send it, close the panel', async () => {
    const before = new Set((await threads()).map((t) => t.id))
    if (!(await visible(composer))) await panelNew()
    await send('Is this paragraph too long for the sheet?')
    check(await until(async () => (await threads()).some((t) => !before.has(t.id))), 'the comment was not posted')
    posted = (await threads()).find((t) => !before.has(t.id))
    await showPanel(false)
    await page.waitForTimeout(400)
    const anchor = posted.anchor
    check(JSON.stringify(anchor.ids) === JSON.stringify([String(texts.about.id)]), `the thread is not on the text layer: ${JSON.stringify(anchor)}`)
    check(!(await visible(panel)), 'the panel did not close')
    check(await until(async () => visible(pinOf(posted.id)), 30), 'no pin shows with the panel closed')
    const a = (await node(texts.about.id)).area
    const corner = await toPage(a.x + a.width, a.y)
    const pin = await boxOf(pinOf(posted.id))
    check(near(pin.x, corner.x, 4) && near(pin.y + pin.height, corner.y, 4), `the pin is not at the layer's corner: ${JSON.stringify(pin)} for ${JSON.stringify(corner)}`)
    await snap('pin', true)
    check(anchor.quote === selection?.quote, `the thread does not quote the selected words: ${JSON.stringify(anchor.quote ?? null)}`)
  })

  await step('4-mark-press', ['H6'], 'Press the pin', async () => {
    check(posted, 'no thread to press')
    await selectNothing()
    const pin = await boxOf(pinOf(posted.id))
    check(pin, 'there is no pin to press', 'missing')
    await page.mouse.click(pin.x + pin.width / 2, pin.y + pin.height / 2)
    check(await until(async () => visible(threadBeside), 20), (await visible(panel)) ? 'the pin opens the panel, not the thread beside it' : 'nothing shows the thread')
    await snap('thread', true)
    const shown = await boxOf(threadBeside)
    const layer = await screenBox(texts.about.id)
    check(!overlaps(shown, layer), `the thread covers the layer it is about: ${JSON.stringify({ thread: shown, layer })}`)
    check((await threadBeside.textContent()).includes('Is this paragraph too long'), 'the thread beside the pin has not its comment')
  })

  await step('5-panel-to-place', ['H7'], 'Scroll away, then select the thread in the panel', async () => {
    check(posted, 'no thread to select')
    await page.keyboard.press('Escape')
    await until(async () => !(await visible(threadBeside)), 20)
    const surface = await kit.getByTestId('kit-canvas-surface').boundingBox()
    await page.mouse.move(surface.x + surface.width / 2, surface.y + surface.height / 2)
    for (let i = 0; i < 5; i += 1) {
      await page.mouse.wheel(0, 600)
      await page.waitForTimeout(120)
    }
    const inView = async () => {
      const box = await boxOf(pinOf(posted.id))
      const now = await kit.getByTestId('kit-canvas-surface').boundingBox()
      return box && box.y > now.y && box.y + box.height < now.y + now.height && box.x > now.x && box.x + box.width < now.x + now.width
    }
    check(!(await inView()), 'scrolling did not move the pin out of view')
    await snap('away')
    await showPanel(true)
    const row = kit.locator(`[data-testid="design-comments-panel-thread"][data-thread="${posted.id}"]`)
    check(await until(async () => visible(row), 30), 'the thread is not listed in the panel')
    await row.click()
    check(await until(inView, 40), 'the document did not come back to the pin')
    await snap('back', true)
    check(await until(async () => (await markerOf(posted.id).first().getAttribute('data-selected')) !== null, 20), 'the pin is not drawn stronger')
  })

  await step('6-edit-follows', ['H8'], 'Type inside the commented words, delete some, type before them, then delete the layer', async () => {
    check(posted, 'no thread to follow')
    await page.keyboard.press('Escape')
    await showPanel(false)
    await selectNothing()
    await showLayer(texts.about.id)
    const id = texts.about.id
    const at = async () => (await threadOf(posted.id))?.anchor
    const corner = async () => {
      const a = (await node(id)).area
      return toPage(a.x + a.width, a.y)
    }
    const pinAtCorner = async () => {
      const pin = await boxOf(pinOf(posted.id))
      const c = await corner()
      return pin && near(pin.x, c.x, 6) && near(pin.y + pin.height, c.y, 6)
    }
    // Inside the commented words.
    const a = (await node(id)).area
    const inside = await toPage(a.x + 40, a.y + 10)
    await selectLayer(id)
    await page.mouse.dblclick(inside.x, inside.y)
    if (!(await until(async () => (await inspect()).editing === 'text', 20))) await page.keyboard.press('Enter')
    check(await until(async () => (await inspect()).editing === 'text', 20), 'the text layer does not take typing')
    await page.mouse.click(inside.x, inside.y)
    await page.keyboard.type('XYZ ')
    await settle()
    check(JSON.stringify((await at())?.ids) === JSON.stringify([String(id)]), `typing inside moved the thread off its layer: ${JSON.stringify(await at())}`)
    check(await until(pinAtCorner, 20), 'the pin left the layer after typing inside')
    await snap('widened')
    for (let i = 0; i < 6; i += 1) await page.keyboard.press('Backspace')
    await settle()
    check(await until(pinAtCorner, 20), 'the pin left the layer after deleting')
    await snap('narrowed')
    const left = await toPage(a.x + 1, a.y + 10)
    await page.mouse.click(left.x, left.y)
    await page.keyboard.type('Q')
    await settle()
    check(await until(pinAtCorner, 20), 'the pin left the layer after typing before the words')
    await snap('moved')
    // The whole layer deleted: the thread stays where it was, on the nearest layer still there.
    await page.keyboard.press('Escape')
    await until(async () => (await inspect()).editing === 'none', 20)
    await until(async () => JSON.stringify((await inspect()).selection) === JSON.stringify([id]), 20)
    const was = await boxOf(pinOf(posted.id))
    await page.keyboard.press('Delete')
    check(await until(async () => (await node(id).catch(() => null)) === null || !(await inspect()).selection.includes(id), 30), 'the layer was not deleted')
    check(await until(async () => JSON.stringify((await at())?.ids) === JSON.stringify([String(texts.about.parent)]), 30), `the thread is not on the layer's parent: ${JSON.stringify(await at())}`)
    const now = await boxOf(pinOf(posted.id))
    check(now && was && near(now.x, was.x, 2) && near(now.y, was.y, 2), `the pin moved when its layer was deleted: ${JSON.stringify({ was, now })}`)
    check((await threadOf(posted.id))?.orphaned !== true, 'the thread is marked as having lost its place (design re-pins it)')
    await showPanel(true)
    await snap('gone', true)
    await showPanel(false)
    // Undo brings the layer back, and the thread is on it again.
    await dk(() => document.querySelector('.kui-app')?.focus())
    await page.keyboard.press('ControlOrMeta+z')
    check(await until(async () => JSON.stringify((await at())?.ids) === JSON.stringify([String(id)]), 30), `undo does not put the thread back on its layer: ${JSON.stringify(await at())}`)
  })

  // Saved now, for the next people to open.
  await selectNothing()
  const saved = await save()
  if (!saved) console.log(`  NOTE ${which} the document did not save`)
  const kept = (await threads()).map(({ id, anchor, resolved }) => ({ id, anchor, resolved }))

  await step('7-commenter', ['H9'], 'Reopen as a person who may only comment; select the title, start a comment from its menu, send it', async () => {
    await openDocument('commenter')
    texts = await sampleTexts()
    await showLayer(texts.title.id)
    // Can a commenter select words? (The engine refuses text editing in a read-only design.)
    const box = await screenBox(texts.title.id)
    await page.mouse.dblclick(box.x + 30, box.y + box.height / 2)
    await page.waitForTimeout(500)
    const words = (await inspect()).editing === 'text'
    console.log(`  NOTE ${which} 7-commenter a commenter ${words ? 'can' : 'cannot'} select words in a text layer`)
    await selectNothing()
    await clickLayer(texts.title.id)
    check(JSON.stringify((await inspect()).selection) === JSON.stringify([texts.title.id]), 'a person who may only comment cannot select a layer')
    const row = await contextRow(box.x + box.width / 2, box.y + box.height / 2)
    await snap('menu')
    check(row, 'the layer menu has no New Comment row', 'missing')
    await row.click()
    check(await until(async () => visible(composer), 30), 'no comment field opened')
    const before = (await threads()).length
    await send('A commenter asks about this title.')
    check(await until(async () => (await threads()).length === before + 1), 'the comment was not posted')
    const mine = (await threads()).find((t) => (t.comments?.[0]?.body ?? '').startsWith('A commenter asks'))
    commenters = mine ?? null
    await showPanel(false)
    check(await until(async () => visible(pinOf(mine.id)), 30), 'the commenter\'s thread has no pin')
    await snap('posted', true)
    check(JSON.stringify(mine.anchor.ids) === JSON.stringify([String(texts.title.id)]), `the thread is not on the selected layer: ${JSON.stringify(mine.anchor)}`)
  })

  await step('8-reopen', ['H5', 'H8'], 'Reopen the saved design as its editor', async () => {
    await openDocument(null)
    texts = await sampleTexts()
    const keptIds = new Set(kept.map((t) => t.id))
    const back = (await threads()).filter((t) => keptIds.has(t.id)).map(({ id, anchor, resolved }) => ({ id, anchor, resolved }))
    check(JSON.stringify(back) === JSON.stringify(kept), `the threads differ after reopening: ${JSON.stringify(back)} != ${JSON.stringify(kept)}`)
    if (commenters) {
      const theirs = (await threads()).find((t) => t.id === commenters.id)
      check(theirs?.comments?.[0]?.body === 'A commenter asks about this title.', "the commenter's thread is lost after reopening")
    }
    if (posted) {
      await showLayer(texts.about.id)
      check(await until(async () => visible(pinOf(posted.id)), 30), 'the pin is not drawn after reopening')
      await snap('pin', true)
    }
  })

  await step('9-entries', ['H3'], 'Start New Comment from the panel, the shortcut, the menus on a layer, on words and on the canvas, and beside the selection', async () => {
    const entries = []
    await selectNothing()
    await showLayer(texts.title.id)
    await clickLayer(texts.title.id)
    // The panel's New.
    entries.push(['panel New', (await panelNew()) ? null : 'the panel has no New'])
    await cancelNew()
    await showPanel(false)
    // The shortcut.
    await clickLayer(texts.title.id)
    await page.keyboard.press(newCommentKey())
    entries.push([`the shortcut ${newCommentKey()}`, (await until(async () => visible(composer), 20)) ? null : `${newCommentKey()} does not start a comment`])
    await cancelNew()
    await showPanel(false)
    // The menu on a layer.
    const box = await screenBox(texts.title.id)
    let row = await contextRow(box.x + box.width / 2, box.y + box.height / 2)
    await snap('menu', true)
    if (row) await row.click()
    entries.push(['the layer menu', row && (await until(async () => visible(composer), 20)) ? null : 'the layer menu has no New Comment'])
    await closeMenu()
    await cancelNew()
    await showPanel(false)
    // The menu on selected words.
    await selectNothing()
    await dragText(texts.title.id, 8, 80)
    row = await contextRow(box.x + 40, box.y + box.height / 2)
    if (row) await row.click()
    entries.push(['the words menu', row && (await until(async () => visible(composer), 20)) ? null : 'the menu on selected words has no New Comment'])
    await closeMenu()
    await cancelNew()
    await showPanel(false)
    await selectNothing()
    // The menu on the canvas with nothing under the pointer.
    const blank = await blankSpot()
    check(blank, 'no place on the canvas beside the frames is in view')
    // The page point under the pointer (the canvas may move once the panel opens).
    const blankAt = await toDoc(blank.x, blank.y)
    row = await contextRow(blank.x, blank.y)
    const selectedThen = (await inspect()).selection
    if (selectedThen.length) console.log(`  NOTE ${which} 9-entries the menu on the canvas opened with ${JSON.stringify(selectedThen)} selected`)
    await snap('canvas-menu')
    if (row) await row.click()
    // The menu on the empty canvas: New Comment goes at the point the menu was opened at (its
    // pending pin's corner, the pin's bottom left, is that point).
    const opened = row && (await until(async () => visible(composer), 20))
    if (opened) await until(async () => (await pending.count()) === 1, 20)
    await settle()
    const pinBox = opened ? await pending.boundingBox().catch(() => null) : null
    const placed = pinBox ? await toDoc(pinBox.x, pinBox.y + pinBox.height) : null
    const zoom = await dk(() => window.designKit.canvas.current.view().zoom)
    const atPoint = placed && Math.hypot(placed.x - blankAt.x, placed.y - blankAt.y) <= 3 / zoom
    entries.push(['the canvas menu', !row ? 'the menu on the canvas has no New Comment' : !opened ? 'the canvas menu\'s New Comment opens no field' : atPoint ? null : `the new comment is not at the point pressed (${JSON.stringify(placed)} vs ${JSON.stringify(blankAt)})`])
    await closeMenu()
    await cancelNew()
    await showPanel(false)
    // The comment button beside a selection: design has no bar beside a selection.
    console.log(`  SKIP ${which} 9-entries the selection's button - Design has no bar beside a selection; the shared button ${sdkSelectionButton ? 'is in the installed @kition/sdk but is adopted after its release' : 'is not in the installed @kition/sdk'}`)
    const failed = entries.filter(([, note]) => note)
    for (const [name, note] of entries) console.log(`  ${note ? 'FAIL' : 'PASS'} ${which} 9-entries ${name}${note ? ` - ${note}` : ''}`)
    check(!failed.length, failed.map(([, note]) => note).join('; '))
  })

  await step('10-nothing', ['H2'], 'With nothing selected, New Comment, Escape; again, then press a place and send', async () => {
    await selectNothing()
    const before = (await threads()).length
    await showPanel(true)
    const start = kit.getByTestId('design-comments-panel-new')
    await start.click()
    const armed = await until(async () => visible(place), 20)
    await snap('place')
    if (!armed) {
      if (await visible(composer)) {
        await send('Nothing was selected.')
        await page.waitForTimeout(800)
        const made = (await threads()).length > before ? (await threads()).at(-1) : null
        throw new Check(`New Comment with nothing selected does not ask for a place: ${made ? `the thread went to ${JSON.stringify(made.anchor)}` : 'sending it made no thread'}`)
      }
      throw new Check('New Comment with nothing selected does nothing')
    }
    await page.keyboard.press('Escape')
    check(await until(async () => !(await visible(place)), 20), 'Escape does not cancel pressing a place')
    check((await threads()).length === before, 'Escape left a thread')
    await start.click()
    check(await until(async () => visible(place), 20), 'New Comment does not ask for a place again')
    const box = await screenBox(texts.title.id)
    const spot = { x: box.x + box.width + 60, y: box.y + box.height + 30 }
    const expected = await toDoc(spot.x, spot.y)
    await page.mouse.click(spot.x, spot.y)
    check(await until(async () => visible(composer), 20), 'pressing a place does not open the comment field')
    check(await until(async () => visible(pending), 20), 'the pressed place is not marked while the comment is written')
    await send('Leave this space empty.')
    check(await until(async () => (await threads()).length === before + 1), 'the comment was not posted')
    const pointed = (await threads()).find((t) => (t.comments?.[0]?.body ?? '') === 'Leave this space empty.')
    check(pointed && near(pointed.x, expected.x, 3) && near(pointed.y, expected.y, 3), `the thread is not at the pressed place: ${JSON.stringify(pointed && { x: pointed.x, y: pointed.y, anchor: pointed.anchor })} for ${JSON.stringify(expected)}`)
    await showPanel(false)
    check(await until(async () => visible(pinOf(pointed.id)), 20), 'the place has no pin')
    await snap('posted', true)
  })

  await step('11-keyboard', ['H10'], 'After sending, and after Escape in the field, the next key goes to the document', async () => {
    await selectNothing()
    await showPanel(false)
    const tool = async () => (await inspect()).tool
    const startComment = async () => {
      await clickLayer(texts.title.id)
      const box = await screenBox(texts.title.id)
      const row = await contextRow(box.x + box.width / 2, box.y + box.height / 2)
      if (row) await row.click()
      else {
        await closeMenu()
        await panelNew()
      }
      return until(async () => visible(composer), 20)
    }
    check(await startComment(), 'no comment field opened')
    await send('Check the keyboard.')
    await until(async () => !(await visible(composer)), 20)
    await page.waitForTimeout(300)
    await page.keyboard.press('r')
    check(await until(async () => (await tool()) !== 'move', 15), `after sending, R does not reach the document (the keyboard is on ${await dk(() => document.activeElement?.getAttribute('data-testid') ?? document.activeElement?.className ?? document.activeElement?.tagName)})`)
    await page.keyboard.press('v')
    await until(async () => (await tool()) === 'move', 15)
    await showPanel(false)
    check(await startComment(), 'no comment field opened the second time')
    await page.keyboard.press('Escape')
    await until(async () => !(await visible(composer)), 20)
    await page.waitForTimeout(300)
    await page.keyboard.press('r')
    check(await until(async () => (await tool()) !== 'move', 15), 'after Escape, R does not reach the document')
    await page.keyboard.press('v')
    await until(async () => (await tool()) === 'move', 15)
  })

  await step('12-viewer', ['H9', 'H5', 'H6'], 'Reopen as a person who may only view: see the pins, open a thread, no New', async () => {
    await showPanel(false)
    await selectNothing()
    await save()
    await openDocument('viewer')
    texts = await sampleTexts()
    await showLayer(texts.about.id)
    const pins = kit.locator('[data-testid^="design-comment-pin-"]')
    check(await until(async () => (await pins.count()) > 0, 30), 'a viewer sees no pins')
    const first = posted ? pinOf(posted.id) : pins.first()
    const box = await boxOf(first)
    check(box, 'the thread\'s pin is not shown to a viewer')
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
    check(await until(async () => visible(threadBeside), 20), 'pressing a pin shows no thread')
    await snap('thread', true)
    check((await threadBeside.locator('textarea').count()) === 0, 'a viewer can reply')
    await page.keyboard.press('Escape')
    await showPanel(true)
    check(!(await visible(kit.getByTestId('design-comments-panel-new'))), 'a viewer has New in the panel')
    await showPanel(false)
    await dk(() => document.querySelector('.kui-app')?.focus())
    await page.keyboard.press(newCommentKey())
    await page.waitForTimeout(500)
    check(!(await visible(composer)), 'the shortcut starts a comment for a viewer')
  })
} finally {
  await browser.close()
  await server.close()
}
if (record) writeFileSync(join(record, 'result.json'), `${JSON.stringify({ kit: 'design', browser: which, commit, steps, ...(errors.length ? { errors } : {}) }, null, 2)}\n`)
if (errors.length) console.log(`FAIL ${which} page errors - ${errors.join('; ')}`)
const failed = steps.filter((s) => s.status !== 'pass')
if (!record && (failed.length || errors.length)) process.exit(1)
console.log(`${which}: comments by hand ${failed.length ? `${failed.length} steps not passing` : 'passed'}`)
