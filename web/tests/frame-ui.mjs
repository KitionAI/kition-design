// The editor's frame, menus, toolbar and canvas as the frame redesign asks (G-UI1..9), through the
// development host in Chinese, 1280 px wide: the top bar's comments, save state, Ask Agent and
// More, and no Share or people menu in the right panel; the File menu's rows (no second Rename,
// Chinese labels); an icon on every menu row and different icons on the rows of one menu; tools
// and modes that each have their own icon and say their key; a status badge that stays over its
// own frame; an edit that saves itself; and in Classic, File's menu and Undo first.
// node tests/frame-ui.mjs [chromium|webkit]
import { chromium, webkit } from 'playwright'
import { createServer } from 'vite'

const which = process.argv[2] ?? 'chromium'
const server = await createServer({ configFile: new URL('../vite.config.ts', import.meta.url).pathname, server: { port: 0, host: '127.0.0.1' }, logLevel: 'error' })
await server.listen()
const origin = `http://127.0.0.1:${server.httpServer.address().port}`
const browser = await (which === 'webkit' ? webkit : chromium).launch()
const context = await browser.newContext({ viewport: { width: 1280, height: 860 } })
const page = await context.newPage()
const errors = []
let failures = 0
page.on('pageerror', (error) => errors.push(error.message))
const step = (name, ok, detail = '') => {
  if (!ok) failures += 1
  console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ` - ${detail}` : ''}`)
}
const until = async (check, tries = 60) => {
  for (let i = 0; i < tries; i += 1) {
    if (await check().catch(() => false)) return true
    await page.waitForTimeout(100)
  }
  return false
}
const kit = page.frameLocator('#kit')
const frame = () => page.frames().find((f) => f !== page.mainFrame())
const designKit = (body, arg) => frame().evaluate(body, arg)
const MENUS = ['File', 'Edit', 'View', 'Object', 'Text', 'Arrange', 'Vector', 'Preferences', 'Libraries', 'Help']
/** Words a Chinese menu may keep in Latin letters: format and colour space names, and keys. */
const LATIN_OK = /^(CSS|SVG|PNG|JPG|WebP|PDF|XML|Android|fig|sRGB|Esc)$/
const closeMenus = async () => {
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await page.waitForTimeout(150)
}
const open = async (query) => {
  await page.goto(`${origin}/dev.html?${query}`)
  await page.waitForFunction(() => document.getElementById('status')?.textContent?.includes(' open in '), null, { timeout: 90000 })
  await until(async () => (await designKit(() => Boolean(window.designKit?.canvas.current?.view()))) === true, 120)
  await page.waitForTimeout(800)
}
/** The rows of the menu `menu` shows (the last one open): label, icon markup, check, submenu, id. */
const rowsOf = (menu) =>
  menu.locator(':scope > [role^="menuitem"], :scope [role^="menuitem"]').evaluateAll((rows) =>
    rows
      .filter((row) => row.offsetParent && !row.closest('[role="menu"] [role="menu"]'))
      .map((row) => ({
        label: [...row.querySelectorAll('span')].map((part) => part.textContent ?? '').join(' ').trim() || (row.textContent ?? '').trim(),
        text: (row.textContent ?? '').replace(/\s+/g, ' ').trim(),
        // The words of the row without its shortcut (a <kbd>: Ctrl+Shift+I off a Mac, ⌘⇧I on one).
        words: (() => {
          const copy = row.cloneNode(true)
          for (const key of copy.querySelectorAll('kbd')) key.remove()
          return (copy.textContent ?? '').replace(/\s+/g, ' ').trim()
        })(),
        icon: row.querySelector('svg')?.innerHTML ?? '',
        checked: row.getAttribute('aria-checked') === 'true',
        submenu: row.getAttribute('aria-haspopup') === 'menu',
        id: row.getAttribute('data-kit-ui-id') ?? row.getAttribute('data-testid') ?? '',
      })),
  )

/** The pixels of the window in an RGBA array, read back in the page: [width, data]. */
async function pixels() {
  const png = (await page.screenshot()).toString('base64')
  return page.evaluate(async (data) => {
    const image = new Image()
    image.src = `data:image/png;base64,${data}`
    await image.decode()
    const canvas = document.createElement('canvas')
    canvas.width = image.width
    canvas.height = image.height
    const context = canvas.getContext('2d')
    context.drawImage(image, 0, 0)
    return { width: image.width, data: Array.from(context.getImageData(0, 0, image.width, image.height).data) }
  }, png)
}
const at = (shot, x, y) => {
  const i = (Math.round(y) * shot.width + Math.round(x)) * 4
  return shot.data.slice(i, i + 3)
}

try {
  await open('locale=zh-CN&modes=menus')

  // G-UI1: the top bar's right side is comments, the save state, Ask Agent and More; the right
  // panel has no Share button (it was always disabled) and no people menu (no live sessions).
  step('the top bar has Comments, Saved, Ask Agent and More', (await kit.getByTestId('design-comments').count()) === 1 && (await kit.getByTestId('design-save-state').getAttribute('data-state')) === 'saved' && (await kit.getByTestId('design-ask-agent').count()) === 1 && (await kit.getByTestId('design-more').count()) === 1)
  step('no Undo, Export or Share in the top bar', (await kit.locator('.kui-frame-top [data-testid="design-undo"], .kui-frame-top [data-testid="design-export"]').count()) === 0)
  step('no Share button and no people menu in the right panel', (await kit.getByTestId('design-share').count()) === 0 && (await kit.getByTestId('design-people').count()) === 0)
  step('Present sits in the right panel\'s tab row', (await kit.locator('.design-right-tabs [data-testid="design-present"]').count()) === 1)

  // G-UI2: File: the kit's rows in Chinese with their ellipses, no second Rename, formats translated.
  await kit.getByTestId('design-menu-File').click()
  const file = kit.locator('[role="menu"]').first()
  await file.locator('[role^="menuitem"]').first().waitFor()
  const fileRows = await rowsOf(file)
  const fileText = fileRows.map((row) => row.text).join(' | ')
  step('File has its save state first', (await kit.getByTestId('design-file-status').count()) === 1)
  step('File lists Place image…, Save to version history… and Color profile… in Chinese', ['置入图片…', '保存到版本历史…', '颜色配置文件…'].every((label) => fileText.includes(label)), fileText)
  step('File has no Rename of its own (the host renames the file)', (await kit.locator('[data-kit-ui-id="command:file.rename"]').count()) === 0, fileText)
  await kit.locator('[data-kit-ui-id="menu:File/Export"]').hover()
  await kit.getByTestId('design-file-export-fig').waitFor()
  const formats = await kit.locator('[data-testid^="design-file-export-"]').allTextContents()
  step('File › Export names its formats in Chinese', formats.some((text) => text.includes('实验性')) && !formats.some((text) => /experimental|Vector Drawable/.test(text)), formats.join(', '))
  await closeMenus()

  // G-UI3: every row of every menu has an icon; the rows of one menu (and of each submenu) differ.
  const bare = []
  const same = []
  const latin = []
  const check = (where, rows) => {
    const seen = new Map()
    for (const row of rows) {
      if (!row.icon) bare.push(`${where}: ${row.text}`)
      if (!row.checked && row.icon) {
        if (seen.has(row.icon)) same.push(`${where}: ${seen.get(row.icon)} = ${row.text}`)
        seen.set(row.icon, row.text)
      }
      const words = row.words.replace(/[⌘⇧⌥⌃⌫⇞⇟]+\S*/g, '').match(/[A-Za-z]{2,}/g) ?? []
      if (words.some((word) => !LATIN_OK.test(word))) latin.push(`${where}: ${row.text}`)
    }
  }
  for (const menu of MENUS) {
    await kit.getByTestId(`design-menu-${menu}`).click()
    const top = kit.locator('[role="menu"]').first()
    await top.locator('[role^="menuitem"]').first().waitFor()
    const rows = await rowsOf(top)
    check(menu, rows)
    for (const sub of rows.filter((row) => row.submenu && row.id !== 'menu:File/Export')) {
      await kit.locator(`[data-kit-ui-id="${sub.id}"]`).hover()
      const inner = kit.locator('[role="menu"]').nth(1)
      await inner.locator('[role^="menuitem"]').first().waitFor()
      check(sub.id.replace('menu:', ''), await rowsOf(inner))
      await closeMenus()
      await kit.getByTestId(`design-menu-${menu}`).click()
      await top.locator('[role^="menuitem"]').first().waitFor()
    }
    await closeMenus()
  }
  step('every menu row has an icon', bare.length === 0, bare.join(', '))
  step('the rows of a menu have different icons', same.length === 0, same.join(', '))
  step('no English left in the Chinese menus', latin.length === 0, latin.join(', '))

  // G-UI4: every tool on the toolbar and in its flyouts has its own icon and says its key; the
  // modes (Draw, Design, Prototype, Inspect) do not look like tools.
  const icons = new Map()
  const tips = new Map()
  for (const button of await kit.locator('[data-testid="design-toolbar"] [data-testid^="design-tool-"]').all()) {
    icons.set(await button.getAttribute('data-tool') ?? await button.getAttribute('data-testid'), await button.evaluate((element) => element.querySelector('svg')?.innerHTML ?? ''))
    tips.set(await button.getAttribute('data-tool'), await button.getAttribute('data-tip'))
  }
  for (const caret of await kit.locator('[data-testid^="design-caret-"]').all()) {
    await caret.click()
    const flyout = kit.locator('[data-testid^="design-flyout-"][role="menu"], [role="menu"]').last()
    await flyout.locator('[data-testid^="design-flyout-tool-"]').first().waitFor()
    for (const item of await flyout.locator('[data-testid^="design-flyout-tool-"]').all()) {
      const id = (await item.getAttribute('data-testid')).slice('design-flyout-tool-'.length)
      // A checked row draws a check mark: the toolbar's button shows that tool's icon.
      if ((await item.getAttribute('aria-checked')) !== 'true') icons.set(id, await item.evaluate((element) => element.querySelector('svg')?.innerHTML ?? ''))
    }
    await closeMenus()
  }
  const modes = new Map()
  for (const mode of await kit.locator('[data-testid^="design-mode-"]').all()) modes.set(await mode.getAttribute('data-testid'), await mode.evaluate((element) => element.querySelector('svg')?.innerHTML ?? ''))
  const byIcon = new Map()
  for (const [id, icon] of [...icons, ...modes]) byIcon.set(icon, [...(byIcon.get(icon) ?? []), id])
  const shared = [...byIcon.values()].filter((ids) => ids.length > 1)
  step('every tool and mode has its own icon', icons.size >= 14 && modes.size === 4 && shared.length === 0, `${icons.size} tools, ${modes.size} modes; shared: ${JSON.stringify(shared)}`)
  step('a tool says its name and key', tips.get('move') === '移动  V', JSON.stringify(tips.get('move')))

  // G-UI6: a status badge stays over its own frame: the next frame's name is not covered.
  const view = await designKit(() => window.designKit.canvas.current.view())
  const labels = await designKit(async (zoom) => JSON.parse(await window.designKit.invoke('chrome', zoom)).labels, view.zoom)
  const surface = await kit.getByTestId('kit-canvas-surface').boundingBox()
  const screen = (x, y) => [surface.x + (x - view.x) * view.zoom, surface.y + (y - view.y) * view.zoom]
  const marked = labels.find((label) => label.kind === 'frame' && label.status)
  const next = marked && labels.filter((label) => label.kind !== 'section' && label.y === marked.y && label.x > marked.x).sort((a, b) => a.x - b.x)[0]
  const shot = await pixels()
  const green = ([r, g, b]) => g - r > 50 && g - b > 20
  const greenIn = (x0, x1, y0, y1) => {
    for (let x = Math.ceil(x0); x <= x1; x += 1) for (let y = Math.ceil(y0); y <= y1; y += 1) if (green(at(shot, x, y))) return true
    return false
  }
  if (marked && next) {
    const [mx, my] = screen(marked.x, marked.y)
    const [nx, ny] = screen(next.x, next.y)
    step('the status shows beside its frame\'s name', greenIn(mx, mx + marked.maxWidth + 4, my - 14, my - 3), JSON.stringify({ mx, my, maxWidth: marked.maxWidth }))
    step('and does not cover the next frame\'s name', !greenIn(nx, nx + 50, ny - 14, ny - 2), JSON.stringify({ nx, ny }))
  } else step('the sample has a frame marked Ready for dev beside another', false, JSON.stringify(labels.map((label) => [label.name, label.status?.label])))

  // G-UI7: an edit saves itself; the top bar says Saved again and offers no Save button.
  const version = () => page.evaluate(() => window.devHost.files.get('Sample.kdesign')?.version ?? 0)
  const before = await version()
  await designKit(() => window.designKit.run('shape.rectangle', { x: 0, y: -3000, width: 40, height: 40, props: { name: 'Saved by itself' } }))
  step('an edit saves without Save', await until(async () => (await version()) > before, 80), `version ${before} → ${await version()}`)
  step('and the top bar says Saved', await until(async () => (await kit.getByTestId('design-save-state').getAttribute('data-state')) === 'saved', 40))
  step('no Save button left', (await kit.getByTestId('design-save').count()) === 0)

  // G-UI8: Classic: File opens the File menu, and Undo and Redo come first in the ribbon.
  await open('locale=zh-CN&modes=classic')
  await kit.getByTestId('ribbon-tab-File').click()
  step('Classic: File opens the File menu', await until(async () => (await kit.getByTestId('design-file-status').count()) === 1))
  await closeMenus()
  await kit.getByTestId('ribbon-tab-Object').click()
  const undo = await kit.getByTestId('design-undo').boundingBox()
  const first = await kit.locator('.kui-ribbon-body [data-testid^="design-cmd-"]').first().boundingBox()
  step('Classic: Undo comes first in the ribbon', Boolean(undo && first && undo.x < first.x), JSON.stringify([undo?.x, first?.x]))
  step('no page errors', errors.length === 0, errors.join(' | '))
} catch (error) {
  failures += 1
  console.log(`FAIL ${error instanceof Error ? error.message.split('\n')[0] : String(error)}`)
} finally {
  await browser.close()
  await server.close()
}
process.exit(failures ? 1 : 0)
