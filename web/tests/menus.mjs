// The menus package in a real browser (2.7, 2.5 §17-18): node tests/menus.mjs [chromium|webkit]
// The main menu and the top bar agree, checks follow the engine, the Actions palette, the keymap
// (no key runs twice), the dialogs, the context menus, comments, and View > Show/Hide UI. Starts its own Vite server
// unless DESIGN_ORIGIN names a running one. Prints PASS or FAIL per step.
import { chromium, webkit } from 'playwright'
import { createServer } from 'vite'
import { evidence } from './evidence.mjs'

const which = process.argv[2] ?? 'chromium'
let server = null
let origin = process.env.DESIGN_ORIGIN
if (!origin) {
  server = await createServer({ configFile: new URL('../vite.config.ts', import.meta.url).pathname, server: { port: 0, host: '127.0.0.1' }, logLevel: 'error' })
  await server.listen()
  origin = `http://127.0.0.1:${server.httpServer.address().port}`
}
const browser = await (which === 'webkit' ? webkit : chromium).launch()
const context = await browser.newContext({ viewport: { width: 1440, height: 900 } })
const page = await context.newPage()
const shots = evidence(page, 'menus', which)
const errors = []
let failures = 0
page.on('pageerror', (error) => errors.push(error.message))
if (process.env.SHOTS) page.on('console', (m) => m.type() === 'error' && console.log('CONSOLE', m.text().slice(0, 300)))
const step = (name, ok, detail = '') => {
  if (!ok) {
    failures += 1
    shots.failed(name)
  }
  console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ` - ${detail}` : ''}`)
}
const until = async (check, tries = 60) => {
  for (let i = 0; i < tries; i += 1) {
    if (await check().catch(() => false)) return true
    await page.waitForTimeout(100)
  }
  return false
}

try {
  await page.goto(`${origin}/dev.html?locale=en-US&presence=1`)
  await page.waitForFunction(() => document.getElementById('status')?.textContent?.includes(' open in '), null, { timeout: 60000 })
  const kit = page.frameLocator('#kit')
  const frame = () => page.frames().find((f) => f !== page.mainFrame())
  const designKit = (body, arg) => frame().evaluate(body, arg)
  const inspect = () => designKit(() => window.designKit.inspect)
  await until(async () => (await designKit(() => Boolean(window.designKit?.canvas.current?.view()))) === true, 120)
  await page.waitForTimeout(800)
  const canvas = await kit.getByTestId('kit-canvas-surface').boundingBox()
  const toPage = async (x, y) => {
    const view = await designKit(() => window.designKit.canvas.current.view())
    return { x: canvas.x + (x - view.x) * view.zoom, y: canvas.y + (y - view.y) * view.zoom }
  }
  // The editor's Cmd is the platform's (navigator.platform): Meta on a Mac, Control elsewhere.
  const mod = (await page.evaluate(() => /Mac|iPhone|iPad/i.test(navigator.platform))) ? 'Meta' : 'Control'
  // A row's label: its text without the shortcut (Tessera's menu rows draw it in a <kbd>).
  const labels = (locator) => locator.locator('[role^="menuitem"]').evaluateAll((rows) => rows.map((row) => [...row.children].filter((part) => part.tagName !== 'KBD').map((part) => part.textContent ?? '').join('').trim()))
  const checkedIds = () => designKit(async () => (await window.designKit.query('checked')).ids)
  const focusCanvas = async () => {
    await page.mouse.click(canvas.x + canvas.width - 40, canvas.y + 40)
    await designKit(() => window.designKit.run('select.set', { ids: [] }))
  }

  // 1. The main menu: Actions…, the top menus, Edit ▸ Copy as and Pick color's I.
  await kit.getByTestId('design-main-menu-button').click()
  await until(async () => (await kit.getByTestId('design-main-menu').count()) === 1)
  const top = (await labels(kit.getByTestId('design-main-menu'))).slice(1)
  step('the main menu lists the top menus without Plugins', top.join(',') === 'File,Edit,View,Object,Text,Arrange,Vector,Preferences,Libraries,Help', top.join(','))
  await kit.getByTestId('design-main-menu-edit').hover()
  await until(async () => (await kit.getByTestId('design-main-menu-edit-menu').count()) === 1)
  const edit = await labels(kit.getByTestId('design-main-menu-edit-menu'))
  step('Edit holds Copy as ▸ after Redo, and Pick color', edit[2] === 'Copy as' && edit.includes('Pick color'), edit.slice(0, 4).join(','))
  const pick = await kit.getByTestId('design-menu-edit.pickColor').locator('kbd').textContent()
  step('Pick color shows its key I', pick?.trim() === 'I', pick ?? '')
  await kit.getByTestId('design-main-menu-view').hover()
  await until(async () => (await kit.getByTestId('design-main-menu-view-menu').count()) === 1)
  const shownChecks = await kit.getByTestId('design-main-menu-view-menu').locator('[role="menuitemcheckbox"][aria-checked="true"]').count()
  const engineChecks = (await checkedIds()).filter((id) => ['view.pixelGrid', 'view.layoutGrids', 'view.rulers', 'view.slices', 'view.comments', 'view.pixelPreview', 'view.maskOutlines', 'view.frameOutlines', 'view.proofSrgb'].includes(id)).length
  step('View checks follow the engine', shownChecks === engineChecks, `${shownChecks} vs ${engineChecks}`)
  const rulersBefore = (await checkedIds()).includes('view.rulers')
  await kit.getByTestId('design-menu-view.rulers').click()
  await until(async () => (await checkedIds()).includes('view.rulers') !== rulersBefore)
  step('View ▸ Rulers toggles the engine', (await checkedIds()).includes('view.rulers') !== rulersBefore)
  step('the menu closes after running an item', (await kit.getByTestId('design-main-menu').count()) === 0)

  // 2. The top bar's Edit menu lists what the main menu's does.
  await kit.getByTestId('design-menu-Edit').click()
  await page.waitForTimeout(400)
  const bar = await kit.locator('[role="menu"]').last().locator('[role^="menuitem"]').evaluateAll((rows) => rows.map((row) => row.textContent.trim()))
  const same = edit.every((label) => bar.some((row) => row.startsWith(label)))
  step('the top bar Edit menu agrees with the main menu', same && bar.length >= edit.length, `${bar.length} rows`)
  await page.keyboard.press('Escape')
  await page.waitForTimeout(200)

  // Libraries ▸ Publish library… (upstream's place, between Open libraries and Hide when publishing) opens the libraries view.
  await kit.getByTestId('design-main-menu-button').click()
  await until(async () => (await kit.getByTestId('design-main-menu').count()) === 1)
  await kit.getByTestId('design-main-menu-libraries').hover()
  await until(async () => (await kit.getByTestId('design-main-menu-libraries-menu').count()) === 1)
  const libs = await labels(kit.getByTestId('design-main-menu-libraries-menu'))
  step('Libraries lists Publish library… between Open libraries and Hide when publishing', libs.join(',') === 'Open libraries,Publish library…,Hide when publishing', libs.join(','))
  await kit.getByTestId('design-menu-libraries.publish').click()
  step('Publish library… opens the libraries view with its publish form', await until(async () => (await kit.getByTestId('design-libraries-publish').count()) === 1))
  await page.keyboard.press('Escape')
  await page.waitForTimeout(200)

  // 3. The Actions palette: Cmd+K, search, Enter runs, Recents.
  await focusCanvas()
  await page.keyboard.press(`${mod}+k`)
  await until(async () => (await kit.getByTestId('design-actions-palette').count()) === 1)
  step('Cmd+K opens the Actions palette', (await kit.getByTestId('design-actions-palette').count()) === 1)
  {
    // Upstream: as wide as the toolbar pill plus its 1 px stroke a side, 8 px above it; tabs 24 tall with 8 px sides.
    const pal = await kit.getByTestId('design-actions-palette').boundingBox()
    const pill = await kit.getByTestId('design-toolbar').boundingBox()
    step('the palette sits over the pill, its width and 1 px stroke', Math.abs(pal.x - pill.x) < 0.5 && Math.abs(pal.width - (pill.width + 2)) < 0.5 && Math.abs(pill.y - (pal.y + pal.height) - 7) < 1, `${pal.x},${pal.width},${pal.y + pal.height} vs ${pill.x},${pill.width},${pill.y}`)
    const tab = await kit.getByTestId('design-palette-tab-all').boundingBox()
    step('the palette tabs are 24 px tall', Math.abs(tab.height - 24) < 0.5, String(tab.height))
  }
  await page.keyboard.type('rulers')
  await until(async () => (await kit.getByTestId('design-palette-row-command:view.rulers').count()) === 1)
  const before = (await checkedIds()).includes('view.rulers')
  await page.keyboard.press('Enter')
  await until(async () => (await checkedIds()).includes('view.rulers') !== before)
  step('Enter runs the highlighted action', (await checkedIds()).includes('view.rulers') !== before && (await kit.getByTestId('design-actions-palette').count()) === 0)
  await page.keyboard.press(`${mod}+k`)
  await until(async () => (await kit.getByTestId('design-actions-palette').count()) === 1)
  const first = await kit.getByTestId('design-palette-list').locator('.design-palette-section').first().textContent()
  step('Recents lists it first', first === 'Recents' && (await kit.getByTestId('design-palette-row-command:view.rulers').count()) >= 1, first ?? '')
  await page.keyboard.press('Escape')
  await until(async () => (await kit.getByTestId('design-actions-palette').count()) === 0)

  // 4. Keyboard shortcuts: Ctrl+Shift+? opens the frame's list (CM-S8), search, Escape.
  await focusCanvas()
  await page.keyboard.press('Control+Shift+Slash')
  await until(async () => (await kit.getByTestId('design-shortcuts').count()) === 1)
  step('Ctrl+Shift+? opens Keyboard shortcuts', (await kit.getByTestId('design-shortcuts').count()) === 1)
  await kit.getByTestId('design-shortcuts-search').fill('flatten')
  await until(async () => (await kit.getByTestId('design-shortcut').count()) > 0 && (await kit.getByTestId('design-shortcut').count()) < 10)
  const found = await kit.getByTestId('design-shortcut').evaluateAll((rows) => rows.filter((row) => row.textContent.includes('Flatten')).flatMap((row) => [...row.querySelectorAll('kbd')].map((key) => key.textContent)))
  const flatten = (await designKit(() => window.designKit.query('keymap', { platform: /Mac|iPhone|iPad/i.test(navigator.platform) ? 'mac' : 'other' }))).bindings.find((binding) => binding.id === 'vector.flatten').keys
  step('the search finds Flatten with both keys', flatten.length === 2 && flatten.every((key) => found.includes(key)), `${found.join(' | ')} (keymap ${flatten.join(', ')})`)
  await page.keyboard.press('Escape')
  await until(async () => (await kit.getByTestId('design-shortcuts').count()) === 0)

  // 5. Find through the frame's Cmd+F: the editor frame's find bar (KitCommon CM-S7), no dialog or parameters form.
  await focusCanvas()
  await page.keyboard.press(`${mod}+f`)
  await until(async () => (await kit.getByTestId('design-find-bar').count()) === 1)
  step('Cmd+F opens Find', (await kit.getByTestId('design-find-bar').count()) === 1 && (await kit.locator('.kui-dialog').count()) === 0)
  // Typing finds once it pauses (the find bar's own timing).
  await kit.getByTestId('design-find-bar-input').fill('Light')
  await until(async () => (await inspect()).selection.length > 0)
  step('Find selects the matches', (await inspect()).selection.length > 0, `${(await inspect()).selection.length} selected`)
  const findField = kit.getByTestId('design-find-bar-input')
  const replaceField = kit.getByTestId('design-find-bar-replace-input')
  const toggleReplace = kit.getByTestId('design-find-bar-toggle')
  await toggleReplace.click()
  step('the find bar unfolds Replace', await replaceField.isVisible())
  await toggleReplace.click()
  step('folding Replace keeps the search field', !(await replaceField.isVisible()) && await findField.isVisible())
  await findField.fill('')
  step('clearing the query clears the found layer', await until(async () => (await inspect()).selection.length === 0))
  await findField.fill('Light')
  await until(async () => (await inspect()).selection.length === 1)
  await page.keyboard.press('Escape')
  await until(async () => (await kit.getByTestId('design-find-bar').count()) === 0)
  step('Escape closes the find bar', (await kit.getByTestId('design-find-bar').count()) === 0)
  step('closing the bar clears the found layer', await until(async () => (await inspect()).selection.length === 0))
  // Frame names (findOptions.names): Names finds the page's frames by name, selects the match and renames it.
  const [named] = (await designKit(() => window.designKit.query('prototype'))).frames
  await focusCanvas()
  await page.keyboard.press(`${mod}+f`)
  await until(async () => (await kit.getByTestId('design-find-bar').count()) === 1)
  await kit.getByTestId('design-find-within').selectOption('names')
  step('the find bar offers Frame names', (await kit.getByTestId('design-find-within').locator('option[value="names"]').textContent()) === 'Frame names')
  await findField.fill(named.name)
  step('Names selects the frame of that name', await until(async () => JSON.stringify((await inspect()).selection) === JSON.stringify([named.id])), JSON.stringify((await inspect()).selection))
  await kit.getByTestId('design-find-bar-toggle').click()
  await replaceField.fill('Renamed by find')
  await kit.getByTestId('design-find-bar-replace').click()
  const frameName = async () => (await designKit(() => window.designKit.query('prototype'))).frames.find((f) => f.id === named.id)?.name
  step('Replace in names renames the frame', await until(async () => (await frameName()) === 'Renamed by find'), await frameName())
  await designKit(() => window.designKit.run('edit.undo'))
  await until(async () => (await frameName()) === named.name)
  await kit.getByTestId('design-find-within').selectOption('text')
  await page.keyboard.press('Escape')
  await until(async () => (await kit.getByTestId('design-find-bar').count()) === 0)

  // 6. Rename layers: two layers, F2 (the keymap's second key), a pattern, one undo step.
  const doc = await designKit(() => window.designKit.query('document', { depth: 1 }))
  const frames = doc.pages[0].children.filter((child) => child.kind === 'frame').slice(0, 2)
  await designKit((ids) => window.designKit.run('select.set', { ids }), frames.map((f) => f.id))
  await page.mouse.move(canvas.x + canvas.width - 40, canvas.y + 40)
  await frame().evaluate(() => document.querySelector('[data-testid="kit-canvas-surface"]')?.focus())
  await page.keyboard.press('F2')
  await until(async () => (await kit.getByTestId('design-dialog-rename').count()) === 1)
  step('F2 with two layers opens Rename layers', (await kit.getByTestId('design-dialog-rename').count()) === 1)
  step('and no inline rename starts in Layers', (await kit.getByTestId('design-layer-rename').count()) === 0 && JSON.stringify((await inspect()).selection) === JSON.stringify(frames.map((f) => f.id)))
  await kit.getByTestId('design-rename-to').fill('Screen $n')
  if (process.env.SHOTS) {
    await page.waitForTimeout(500)
    await page.screenshot({ path: '/tmp/wp6/test-rename.png' })
    console.log('DEBUG', await kit.getByTestId('design-rename-to').inputValue(), await kit.locator('.design-dialog').count())
  }
  await until(async () => (await kit.getByTestId('design-rename-preview').textContent()).includes('Screen 2'))
  const preview = await kit.getByTestId('design-rename-preview').textContent()
  step('the preview numbers them', preview.includes('Screen 1') && preview.includes('Screen 2'), preview)
  await kit.getByTestId('design-rename-apply').click()
  const names = async () => (await designKit(() => window.designKit.query('document', { depth: 1 }))).pages[0].children.filter((c) => c.kind === 'frame').map((c) => c.name)
  await until(async () => (await names()).filter((name) => /^Screen \d$/.test(name)).length === 2)
  step('Rename renames both', (await names()).filter((name) => /^Screen \d$/.test(name)).length === 2, (await names()).join(','))
  await designKit(() => window.designKit.run('edit.undo'))
  await until(async () => (await names()).filter((name) => /^Screen \d$/.test(name)).length === 0)
  step('one undo takes it back', (await names()).filter((name) => /^Screen \d$/.test(name)).length === 0)

  // 7. No key runs twice: Cmd+G groups, Cmd+Backspace ungroups (the engine's Delete must not run).
  await page.mouse.click(canvas.x + canvas.width - 40, canvas.y + 40)
  await designKit((ids) => window.designKit.run('select.set', { ids }), frames.map((f) => f.id))
  const layers = (await inspect()).layers
  await page.keyboard.press(`${mod}+g`)
  await until(async () => (await inspect()).layers === layers + 1)
  step('Cmd+G groups (the frame binding)', (await inspect()).layers === layers + 1)
  await page.keyboard.press(`${mod}+Backspace`)
  await until(async () => (await inspect()).layers === layers)
  await page.waitForTimeout(300)
  step('Cmd+Backspace ungroups and deletes nothing', (await inspect()).layers === layers, `${(await inspect()).layers} vs ${layers}`)

  // 8. The canvas context menu: right-click a frame selects it; Select layer ▸; an item runs.
  await designKit(() => window.designKit.run('select.set', { ids: [] }))
  const target = frames[0]
  const area = (await inspect()).area
  const point = await toPage(target.area.x - area.x + target.area.width / 2, target.area.y - area.y + 20)
  await page.mouse.click(point.x, point.y, { button: 'right' })
  await until(async () => (await kit.getByTestId('design-context-menu').count()) === 1)
  step('a right-click opens the context menu', (await kit.getByTestId('design-context-menu').count()) === 1)
  await until(async () => (await inspect()).selection.length > 0)
  step('and selects what it lands on', (await inspect()).selection.length > 0)
  const firstRows = (await labels(kit.getByTestId('design-context-menu'))).slice(0, 5)
  step('the selection menu starts with the clipboard and New Comment', firstRows.join(',') === 'Cut,Copy,Paste,Delete,New Comment', firstRows.join(','))
  await kit.getByTestId('design-context-select-layer').hover()
  await until(async () => (await kit.getByTestId('design-context-select-layer-menu').count()) === 1)
  const under = await kit.getByTestId('design-context-select-layer-menu').locator('[role^="menuitem"]').count()
  step('Select layer ▸ lists the layers under the point', under > 0, `${under}`)
  // Upstream's availability: every offered command is enabled, even Detach on a frame.
  const greyed = async (id) => kit.getByTestId(`design-context-${id}`).isDisabled()
  step('the menu greys nothing that is offered (Detach on a frame, as upstream)', !(await greyed('component.detach')) && !(await kit.getByTestId('design-clipboard-copy').isDisabled()) && !(await kit.getByTestId('design-clipboard-paste').isDisabled()))
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await page.waitForTimeout(200)
  await designKit(() => window.designKit.run('select.set', { ids: [] }))
  const empty = { x: canvas.x + canvas.width - 30, y: canvas.y + 30 }
  await page.mouse.click(empty.x, empty.y, { button: 'right' })
  await until(async () => (await kit.getByTestId('design-context-menu').count()) === 1)
  const plain = await labels(kit.getByTestId('design-context-menu'))
  // New Comment on the empty canvas comments on the point pressed (comments-by-hand-1216, plan 5.2 D1).
  step('without a selection: New Comment, Paste here, Select all and the view items', plain.join(',') === 'New Comment,Paste here,Select all,Show/Hide UI,Zoom to fit,Rulers,Pixel grid', plain.join(','))
  await kit.getByTestId('design-context-edit.selectAll').click()
  await until(async () => (await inspect()).selection.length > 1)
  step('Select all runs from it', (await inspect()).selection.length > 1)

  // A right-clicked ruler guide adds Remove guide on top.
  await designKit(() => window.designKit.run('select.set', { ids: [] }))
  if (!(await checkedIds()).includes('view.rulers')) await designKit(() => window.designKit.editor.run('view.rulers'))
  const guides = async () => designKit(async () => JSON.parse(await window.designKit.invoke('chrome', window.designKit.canvas.current.view().zoom)).guides)
  // A guide of a top-level frame (the chrome draws frame guides; page guides span no frame).
  const guidesBefore = (await guides()).length
  await designKit((id) => window.designKit.run('guide.add', { vertical: true, offset: 100, frame: id }), target.id)
  await designKit(() => window.designKit.refresh())
  await until(async () => (await guides()).length === guidesBefore + 1)
  const shown = (await guides()).find((guide) => guide.owner === target.id && guide.vertical && Math.abs(guide.offset - 100) < 0.5)
  const at = await toPage((shown.a[0] + shown.b[0]) / 2, (shown.a[1] + shown.b[1]) / 2)
  await page.mouse.click(at.x, at.y, { button: 'right' })
  await until(async () => (await kit.getByTestId('design-context-guide.remove').count()) === 1)
  step('a right-clicked guide offers Remove guide', (await kit.getByTestId('design-context-guide.remove').count()) === 1)
  await kit.getByTestId('design-context-guide.remove').click()
  await until(async () => (await guides()).length === guidesBefore)
  step('Remove guide removes it', (await guides()).length === guidesBefore)

  // 9. Preferences and Color profile (an engine UI request).
  await designKit(() => window.designKit.run('select.set', { ids: [] }))
  await kit.getByTestId('design-main-menu-button').click({ timeout: 5000 })
  await kit.getByTestId('design-main-menu-preferences').hover({ timeout: 5000 })
  if (process.env.SHOTS) {
    await page.screenshot({ path: '/tmp/wp6/test-prefs.png' })
    console.log('DEBUG', await designKit(async () => { try { return (await window.designKit.query('menus')).length } catch (e) { return String(e) } }), await designKit(() => window.designKit.editor.session.failure))
  }
  await until(async () => (await kit.getByTestId('design-menu-app.preferences').count()) === 1)
  await kit.getByTestId('design-menu-app.preferences').click({ timeout: 5000 })
  await until(async () => (await kit.getByTestId('design-dialog-preferences').count()) === 1)
  const keep = async () => (await designKit(() => window.designKit.query('prefs'))).keepTool
  const was = await keep()
  await kit.getByTestId('design-pref-keepTool').click()
  await until(async () => (await keep()) !== was)
  step('Preferences toggles Keep tool selected', (await keep()) !== was)
  await kit.getByTestId('design-pref-keepTool').click()
  await kit.getByTestId('design-dialog-preferences-close').click()
  await designKit(() => window.designKit.editor.run('file.colorProfile'))
  await until(async () => (await kit.getByTestId('design-dialog-color-profile').count()) === 1)
  step('File ▸ Color profile… opens its dialog from the engine', (await kit.getByTestId('design-dialog-color-profile').count()) === 1)
  await kit.getByTestId('design-profile-displayP3').click()
  step('another profile offers Keep appearance', (await kit.getByTestId('design-profile-convert').count()) === 1)
  await kit.getByTestId('design-dialog-color-profile-close').click()

  // File ▸ Save to version history opens the version panel. Saved versions are the host's
  // checkpoints: this page's host keeps none, so the panel says why and offers no save form
  // (tests/versions.mjs saves them where the host keeps them).
  await designKit(() => window.designKit.editor.run('file.saveVersion'))
  await until(async () => (await kit.getByTestId('design-version-history').count()) === 1)
  step('Save to version history opens the version panel', (await kit.getByTestId('design-version-history').count()) === 1)
  step(
    'without the host keeping versions, the panel says why and cannot save',
    (await kit.getByTestId('design-version-unavailable').count()) === 1 && (await kit.getByTestId('design-version-save-form').count()) === 0 && (await kit.getByTestId('design-version-save-toggle').isDisabled()),
  )
  await kit.getByTestId('design-version-close').click()
  await until(async () => (await kit.getByTestId('design-version-history').count()) === 0)

  // View ▸ Panels ▸ Reset panel widths puts a dragged panel back to its width.
  const leftWidth = () => kit.locator('.design-left').evaluate((el) => Math.round(el.getBoundingClientRect().width))
  const edge = await kit.getByTestId('design-edge-left').boundingBox()
  await page.mouse.move(edge.x + edge.width / 2, edge.y + edge.height / 2)
  await page.mouse.down()
  await page.mouse.move(edge.x + edge.width / 2 + 60, edge.y + edge.height / 2, { steps: 6 })
  await page.mouse.up()
  await until(async () => (await leftWidth()) !== 240)
  const dragged = await leftWidth()
  await designKit(() => window.designKit.editor.run('view.panelWidths'))
  await until(async () => (await leftWidth()) === 240)
  step('Reset panel widths puts the left panel back', dragged > 240 && (await leftWidth()) === 240, `${dragged} → ${await leftWidth()}`)

  // The help button: Keyboard shortcuts and About; Getting started (no home screen) and Help page
  // (the dev host serves no host/openUrl) are left out.
  await kit.getByTestId('design-help').click()
  const help = await kit.locator('.kui-layer [role="menu"]').last().locator('[role^="menuitem"]').evaluateAll((rows) => rows.map((row) => row.textContent.trim()))
  step('the help menu lists only what works here', help.length === 2 && help[0].startsWith('Keyboard shortcuts') && help[1].startsWith('About'), help.join(','))
  await page.keyboard.press('Escape')

  // 10. Comments: add one (by the host's person), its pin shows with View ▸ Comments, the thread
  // opens and resolves. The thread is Tessera's CommentThread in the pin's popover (KitCommon CM-C9).
  const added = await designKit(async () => {
    const me = window.designKit.editor.host.init.document.comments?.me
    const r = await window.designKit.run('comment.add', { anchor: { ids: [], point: { x: 100, y: 100 } }, body: 'Check the spacing', ...(me ? { author: me } : {}) })
    await window.designKit.refresh()
    return r
  })
  const pinId = added?.id
  await until(async () => (await kit.locator('[data-testid^="design-comment-pin-"]').count()) > 0)
  step('a comment shows its pin', (await kit.locator('[data-testid^="design-comment-pin-"]').count()) > 0, JSON.stringify(added))
  await kit.locator('[data-testid^="design-comment-pin-"]').first().click()
  await until(async () => (await kit.getByTestId('design-comment-thread').count()) === 1)
  step('a click opens its thread', (await kit.getByTestId('design-comment-thread').count()) === 1)
  await page.evaluate(() => window.devHost.setPeers([{ principal: 'user:sam', name: 'Sam', color: '#118844', selection: [] }]))
  const popover = kit.getByTestId('design-comment-thread')
  // The shared field lists the people after `@` (CM-C11) and writes the one chosen.
  await kit.getByTestId('design-comment-reply-input').click()
  await page.keyboard.type('@Sa')
  await until(async () => (await kit.getByTestId('design-comment-reply-people').count()) === 1)
  await kit.getByTestId('design-comment-reply-people').getByText('Sam', { exact: true }).click()
  step('a host person can be mentioned in a reply', (await kit.getByTestId('design-comment-reply-input').inputValue()) === '@Sam ')
  await kit.getByTestId('design-comment-reply-input').fill('')
  await popover.getByRole('combobox', { name: 'Add reaction' }).selectOption('👍')
  const reaction = popover.getByRole('button', { name: '👍 1' })
  step('reacting counts the host person once', await until(async () => (await reaction.getAttribute('aria-pressed')) === 'true'))
  await reaction.click()
  step('pressing the reaction again removes it', await until(async () => (await reaction.count()) === 0))
  await kit.getByTestId('design-comment-reply-input').fill('Done')
  await page.keyboard.press(`${mod}+Enter`)
  const thread = async () => (await designKit(async () => (await window.designKit.query('comments')).threads))?.find((c) => c.id === String(pinId))
  const replies = async () => ((await thread())?.comments?.length ?? 1) - 1
  await until(async () => (await replies()) === 1)
  step('Mod+Enter posts a reply', (await replies()) === 1)
  // A sent reply gives the keyboard back to the canvas (KitCommon H10, Kition SDK 0.2.6), which
  // closes the thread beside its pin; its pin opens it again for Resolve.
  await until(async () => (await kit.getByTestId('design-comment-thread').count()) === 0)
  step('a sent reply closes its thread', (await kit.getByTestId('design-comment-thread').count()) === 0)
  await kit.getByTestId(`design-comment-pin-${pinId}`).click()
  await until(async () => (await kit.getByTestId('design-comment-thread').count()) === 1)
  step('its pin opens the thread again', (await kit.getByTestId('design-comment-thread').count()) === 1)
  await kit.getByTestId('design-comment-resolve').click()
  await until(async () => (await thread())?.resolved === true)
  step('Resolve resolves the thread', (await thread())?.resolved === true)
  await kit.getByTestId('design-comment-close').click()
  // A resolved thread has no pin until it is selected in the panel (comments-by-hand-1216, plan
  // 5.2 D2); the cancelled drag below is pressed on its pin while it is selected there.
  const pin = kit.getByTestId(`design-comment-pin-${pinId}`)
  await until(async () => (await pin.count()) === 0)
  step('a resolved thread shows no pin', (await pin.count()) === 0)

  // The Comment tool: the Comments panel (the editor frame's, KitCommon CM-C10) lists threads; a
  // press on the canvas starts a draft.
  await designKit(() => window.designKit.tools.select('comment'))
  await until(async () => (await kit.getByTestId('design-comments-panel').count()) === 1)
  step('the Comment tool shows the Comments panel', (await kit.getByTestId('design-comments-panel').count()) === 1)
  await kit.getByTestId('design-comments-panel-filter-all').click()
  const row = kit.locator(`[data-testid="design-comments-panel-thread"][data-thread="${pinId}"]`)
  await until(async () => (await row.count()) === 1)
  step('All comments lists the resolved thread', (await row.count()) === 1)
  await kit.getByTestId('design-comments-panel-filter-mine').click()
  step('Mine includes the resolved thread its author wrote', (await row.count()) === 1)
  await kit.getByTestId('design-comments-panel-filter-unread').click()
  step('Unread leaves out the thread its author has read', (await row.count()) === 0)
  await kit.getByTestId('design-comments-panel-filter-all').click()
  await kit.getByTestId('design-comments-panel-sort').selectOption('position')
  const commentSearch = kit.getByTestId('design-comments-panel-search')
  await commentSearch.fill('no matching thread')
  step('search hides a thread without matching text', (await row.count()) === 0)
  await commentSearch.fill('spacing')
  step('search finds the original message', (await row.count()) === 1)
  await commentSearch.fill('')
  await row.click()
  await until(async () => (await kit.getByTestId('design-comment-thread').count()) === 1)
  step('a row opens its thread', (await kit.getByTestId('design-comment-thread').count()) === 1)
  await until(async () => (await pin.count()) === 1)
  step('the resolved thread selected in the panel shows its pin', (await pin.count()) === 1)
  // A pin drag the browser cancels moves nothing and opens or closes nothing (review #25d): the
  // thread selected in the panel stays open, and no other opens.
  const pinAt = { x: (await thread()).x, y: (await thread()).y }
  const pinBox = await pin.boundingBox()
  await page.mouse.move(pinBox.x + pinBox.width / 2, pinBox.y + pinBox.height / 2)
  await page.mouse.down()
  await page.mouse.move(pinBox.x + pinBox.width / 2 + 40, pinBox.y + pinBox.height / 2 + 30, { steps: 6 })
  await pin.dispatchEvent('pointercancel', { pointerId: 1, isPrimary: true })
  await page.mouse.up()
  await page.waitForTimeout(400)
  const pinNow = await thread()
  const openThreads = async () => kit.getByTestId('design-comment-thread').count()
  const rowSelected = async () => (await row.getAttribute('aria-selected')) ?? (await row.getAttribute('data-selected'))
  step("a cancelled pin drag moves nothing and opens or closes nothing", typeof pinAt.x === "number" && pinNow.x === pinAt.x && pinNow.y === pinAt.y && (await openThreads()) === 1 && (await pin.count()) === 1, `${JSON.stringify(pinAt)} → ${pinNow.x},${pinNow.y}, ${await openThreads()} open, row ${await rowSelected()}`)
  await page.keyboard.press('Escape')
  // The row centred the thread's pin, whose corner is the canvas's centre (pins sit above and right
  // of their point): press on empty canvas below and left of it, not on the pin's edge, which since
  // the canvas reports the view it draws a whole-pixel WebKit click hits.
  const spot = { x: canvas.x + canvas.width / 2 - 40, y: canvas.y + canvas.height / 2 + 40 }
  await page.mouse.click(spot.x, spot.y)
  await until(async () => (await kit.getByTestId('design-comment-draft').count()) === 1)
  step('a press with the Comment tool starts a draft', (await kit.getByTestId('design-comment-draft').count()) === 1)
  const count = async () => (await designKit(async () => (await window.designKit.query('comments', { page: 'all' })).threads.length))
  const had = await count()
  await kit.getByTestId('design-comment-draft-text-input').fill('A new note')
  await page.keyboard.press(`${mod}+Enter`)
  await until(async () => (await count()) === had + 1)
  step('Mod+Enter posts the draft as a thread', (await count()) === had + 1)
  // With nothing else done, the post opens its thread once the editor has refreshed after the
  // engine took it.
  await until(async () => (await kit.getByTestId('design-comment-thread').count()) === 1)
  step('the posted thread opens', (await kit.getByTestId('design-comment-thread').count()) === 1)
  // A press on the canvas while a post is on its way wins: the posted thread stays closed and the
  // press's own result stays (regressions/issue-comment-post-reopens). The editor's refresh after
  // the engine took the comment is held until the press is done, so the order is the same on
  // every run.
  await page.keyboard.press('Escape')
  await page.mouse.click(spot.x + 60, spot.y + 40)
  await until(async () => (await kit.getByTestId('design-comment-draft').count()) === 1)
  await kit.getByTestId('design-comment-draft-text-input').fill('Another note')
  await designKit(() => {
    const doc = window.designKit.doc
    const { execute, tool } = doc
    const hold = { added: false, held: false }
    hold.gate = new Promise((resolve) => {
      hold.release = resolve
    })
    doc.execute = async function (command, ...rest) {
      const answer = await execute.call(this, command, ...rest)
      if (command === 'comment.add') {
        doc.execute = execute
        hold.added = true
      }
      return answer
    }
    // The editor's refresh is the settled `tool` call with no arguments (DesignKit.refresh).
    doc.tool = async function (name, args, ...rest) {
      if (hold.added && name === 'tool' && Array.isArray(args) && args.length === 0) {
        doc.tool = tool
        hold.held = true
        await hold.gate
      }
      return tool.call(this, name, args, ...rest)
    }
    window.commentPostHold = hold
  })
  await page.keyboard.press(`${mod}+Enter`)
  await until(async () => (await designKit(() => window.commentPostHold.held)) === true)
  step('the post waits for the editor to refresh', (await designKit(() => window.commentPostHold.held)) === true && (await count()) === had + 2)
  // The person presses elsewhere on the canvas: the Comment tool starts a new draft there.
  await page.mouse.click(spot.x - 120, spot.y + 80)
  const newDraft = async () => (await kit.getByTestId('design-comment-draft').count()) === 1 && (await kit.getByTestId('design-comment-draft-text-input').inputValue()) === ''
  await until(newDraft)
  step('a press while the post is on its way starts a new draft', await newDraft())
  // Release the refresh and wait until it has settled (the editor's local revision moves when it
  // does; the post acts right after it, before React draws), then two frames for React to draw.
  const settled = () => Number(String(window.designKit.revision).split('.').pop())
  const refreshes = await designKit(settled)
  await designKit(() => window.commentPostHold.release())
  await until(async () => (await designKit(settled)) > refreshes)
  await designKit(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))))
  step('the post leaves the new draft open and its thread closed', (await kit.getByTestId('design-comment-draft').count()) === 1 && (await kit.getByTestId('design-comment-thread').count()) === 0, `drafts ${await kit.getByTestId('design-comment-draft').count()}, threads ${await kit.getByTestId('design-comment-thread').count()}`)
  const posted = (await designKit(async () => (await window.designKit.query('comments', { page: 'all' })).threads))?.find((c) => c.comments[0]?.body === 'Another note')?.id
  const postedPin = kit.getByTestId(`design-comment-pin-${posted}`)
  await until(async () => (await postedPin.count()) === 1)
  step('its pin shows, not open', typeof posted === 'number' && (await postedPin.count()) === 1 && (await postedPin.getAttribute('data-open')) === null, `pin ${posted}`)
  await page.keyboard.press('Escape')
  await until(async () => (await kit.getByTestId('design-comment-draft').count()) === 0)
  step('Escape then closes the new draft and opens nothing', (await kit.getByTestId('design-comment-draft').count()) === 0 && (await kit.getByTestId('design-comment-thread').count()) === 0)
  // The engine takes the tool change after the editor's next render: until then a press on the
  // canvas is still the Comment tool's and starts a draft (which the Escape below would close).
  await designKit(() => window.designKit.tools.select('move'))
  await until(async () => (await inspect()).tool === 'move')

  // View > Panels > Show/Hide UI hides the panels, the toolbar and the help button (the editor's
  // own: the frame has no Focus display since KitCommon 1.0); with nothing selected, Escape shows them.
  await focusCanvas()
  const shell = kit.getByTestId('design-shell')
  const modeBefore = await shell.getAttribute('data-ui')
  await kit.getByTestId('design-menu-View').click()
  await kit.locator('[role^="menuitem"]').filter({ hasText: /^Panels/ }).hover()
  await kit.getByTestId('design-control-view.toggleUi').click()
  step('View > Show/Hide UI hides the UI', await until(async () => (await shell.getAttribute('data-ui')) === 'hidden'))
  // Where the Escape went, for the step's detail: the keyboard's target, and whether any window
  // listener stopped or took it.
  await designKit(() => {
    window.focusEscape = 'stopped before the window bubble phase'
    const seen = (event) => {
      if (event.key !== 'Escape') return
      window.removeEventListener('keydown', seen)
      window.focusEscape = `reached the window bubble phase, ${event.defaultPrevented ? 'taken' : 'not taken'}`
    }
    window.addEventListener('keydown', seen)
    const early = (event) => {
      if (event.key !== 'Escape') return
      document.removeEventListener('keydown', early, true)
      window.focusEscapeEarly = 'reached the document capture phase'
    }
    window.focusEscapeEarly = 'stopped at the window capture phase'
    document.addEventListener('keydown', early, true)
    // Who stops it: the stack of the first stopPropagation on an Escape key.
    const stop = Event.prototype.stopPropagation
    window.focusEscapeStopper = 'none'
    window.focusEscapeRestore = () => {
      Event.prototype.stopPropagation = stop
    }
    Event.prototype.stopPropagation = function () {
      if (this.type === 'keydown' && this.key === 'Escape' && window.focusEscapeStopper === 'none') {
        window.focusEscapeStopper = (new Error().stack ?? '').split("\n").slice(1, 9).map((line) => line.trim().replace(/https?:\/\/[^/]+/, '').replace(/\?[^:]*/, '')).join(' < ')
        Event.prototype.stopPropagation = stop
      }
      return stop.call(this)
    }
    const at = document.activeElement
    window.focusEscapeTarget = at ? `${at.tagName.toLowerCase()}${at.getAttribute('data-testid') ? `[${at.getAttribute('data-testid')}]` : ''}${at.className && typeof at.className === 'string' ? `.${at.className.split(' ')[0]}` : ''}` : 'none'
  })
  await page.keyboard.press('Escape')
  const focusLeft = await until(async () => (await shell.getAttribute('data-ui')) === modeBefore)
  await designKit(() => window.focusEscapeRestore())
  const where = await designKit(() => ({
    escape: window.focusEscape,
    early: window.focusEscapeEarly,
    stopper: window.focusEscapeStopper,
    active: window.designKit.tools.active,
    wantsText: window.designKit.tools.wantsText,
    selection: window.designKit.inspect.selection.length,
    target: window.focusEscapeTarget,
    threads: document.querySelectorAll('[data-testid="design-comment-thread"]').length,
    drafts: document.querySelectorAll('[data-testid="design-comment-draft"]').length,
    openPins: [...document.querySelectorAll('.design-comment-pin[data-open]')].map((pin) => pin.getAttribute('data-testid')),
    tool: window.designKit.inspect.tool,
  }))
  step('Escape shows the UI Show/Hide UI hid', focusLeft, `${modeBefore} -> ${await shell.getAttribute('data-ui')}; ${JSON.stringify(where)}`)
} catch (error) {
  failures += 1
  shots.failed('error')
  console.log(`FAIL ${error instanceof Error ? error.message.split('\n').slice(0, 12).join(' / ') : String(error)}`)
} finally {
  if (errors.length) console.log(`page errors:\n${errors.slice(0, 8).join('\n')}`)
  await shots.settled()
  await browser.close()
  await server?.close()
}
process.exit(failures ? 1 : 0)
