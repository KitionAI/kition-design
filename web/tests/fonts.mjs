// The fonts the editor serves its engine (src/engine.ts), with the built engine and no browser:
//   node tests/fonts.mjs
// Every listed file is in the package with its licence; with them Korean text draws real glyphs, each
// syllable its own, not the missing-glyph box, and Latin and Chinese text looks as it does without the
// Korean face. Needs `pnpm engine`. Prints PASS or FAIL per step.
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { ENGINE_FONTS } from '../src/engine.ts'

const web = fileURLToPath(new URL('..', import.meta.url))
const fonts = path.join(web, 'public/fonts')
const engineDir = path.join(web, 'public/engine')
const KOREAN = 'NanumGothic-Regular.ttf'
let failed = 0
const step = (what, ok, detail = '') => {
  if (!ok) failed += 1
  console.log(`${ok ? 'PASS' : 'FAIL'}: ${what}${detail ? ` (${detail})` : ''}`)
}

const absent = ENGINE_FONTS.filter((file) => !fs.existsSync(path.join(fonts, file)))
step('every served font is in the package', absent.length === 0, absent.join(', '))
step('Nanum Gothic is served last, with its licence', ENGINE_FONTS.at(-1) === KOREAN && fs.existsSync(path.join(fonts, 'NanumGothic-OFL.txt')))

const engine = await import(pathToFileURL(path.join(engineDir, 'kition_design_kit.js')).href)
await engine.default({ module_or_path: fs.readFileSync(path.join(engineDir, 'kition_design_kit_bg.wasm')) })
const give = (files) => files.reduce((families, file) => families + engine.addFont(fs.readFileSync(path.join(fonts, file))), 0)
give(ENGINE_FONTS.filter((file) => file !== KOREAN))

/** `text` in a new text layer, as an export draws it. */
function picture(text) {
  const doc = engine.DesignDocument.create('Fonts.kdesign', 400, 300)
  const { id } = JSON.parse(doc.execute('text.add', JSON.stringify({ text, x: 20, y: 20 })))
  const png = Buffer.from(doc.exportNode(String(id), 'png', 2))
  doc.free()
  return png
}
const same = (a, b) => Buffer.compare(a, b) === 0

const others = ['Quarterly report', '\u4e2d\u6587', '\u3042\u30a2']
const before = others.map(picture)
const boxes = ['\uc548', '\ub155'].map(picture)
step('without the Korean face each syllable is the same box', same(boxes[0], boxes[1]))
step('the engine takes it', give([KOREAN]) === 1)
const glyphs = ['\uc548', '\ub155'].map(picture)
step('with it each syllable is its own glyph', !same(glyphs[0], glyphs[1]) && !same(glyphs[0], boxes[0]) && !same(glyphs[1], boxes[1]))
step('Latin, Chinese and Japanese text looks as it did', others.every((text, i) => same(picture(text), before[i])))

if (failed) {
  console.log(`${failed} failed`)
  process.exit(1)
}
