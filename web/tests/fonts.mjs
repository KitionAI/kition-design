// The font files of the editor's package its engine asks for (`packageResources`), with the
// built engine and no browser:
//   node tests/fonts.mjs
// Every file the engine asks for is in the kit's lock, and in the package, with its licence; a design in Latin asks for none and
// one in Chinese, Korean or Arabic for its own alone. With them Korean text draws real glyphs, each syllable its
// own, not the missing-glyph box, and Latin, Chinese and Japanese text looks as it does without the
// Korean face. Needs `pnpm engine`. Prints PASS or FAIL per step.
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const web = fileURLToPath(new URL('..', import.meta.url))
const lock = JSON.parse(fs.readFileSync(path.join(web, '../resources.lock.json'), 'utf8'))
/** Where the package has the file the engine names `name`: by its content. */
const fileAt = (name) => {
  const file = lock.files.find((file) => file.path === name)
  return file && path.join(web, 'public/resources/fonts', `${file.sha256}${path.extname(name)}`)
}
const engineDir = path.join(web, 'public/engine')
const CHINESE = 'fonts/droid-sans-fallback/DroidSansFallbackFull.ttf'
const KOREAN = 'fonts/nanum-gothic/NanumGothic-Regular.ttf'
const ARABIC = 'fonts/noto-sans-arabic/NotoSansArabic-Variable.ttf'
let failed = 0
const step = (what, ok, detail = '') => {
  if (!ok) failed += 1
  console.log(`${ok ? 'PASS' : 'FAIL'}: ${what}${detail ? ` (${detail})` : ''}`)
}

const licence = (name) => lock.files.find((file) => file.path === name)?.license?.text
const absent = [CHINESE, KOREAN, ARABIC].flatMap((name) => [name, licence(name)]).filter((file) => !file || !fileAt(file) || !fs.existsSync(fileAt(file)))
step('every font is in the package, with its licence', absent.length === 0, absent.join(', '))

const { default: prepare, DesignDocument } = await import(pathToFileURL(path.join(engineDir, 'kition_design_kit.js')).href)
await prepare({ module_or_path: fs.readFileSync(path.join(engineDir, 'kition_design_kit_bg.wasm')) })

/** What the engine asked for, in order; `without` files are told as ones that cannot be read. */
const asked = []
const give = (doc, without) => {
  for (const file of JSON.parse(doc.packageResources())) {
    asked.push(file)
    DesignDocument.addPackageResource(file, without.includes(file) ? new Uint8Array(0) : fs.readFileSync(fileAt(file)))
  }
}

/** `text` in a new text layer, as an export draws it; the engine gets the fonts it asks for before, as in the editor. */
function picture(text, without = []) {
  const doc = DesignDocument.create('Fonts.kdesign', 400, 300)
  const params = JSON.stringify({ text, x: 20, y: 20 })
  doc.commandFonts('text.add', params)
  give(doc, without)
  const { id } = JSON.parse(doc.execute('text.add', params))
  const png = Buffer.from(doc.exportNode(String(id), 'png', 2))
  doc.free()
  return png
}
const same = (a, b) => Buffer.compare(a, b) === 0

/** The width a new text layer keeps in the design, and whether its command waited for a font. */
function stored(text) {
  const doc = DesignDocument.create('First.kdesign', 400, 300)
  const params = JSON.stringify({ text, x: 20, y: 20 })
  const waits = JSON.parse(doc.commandFonts('text.add', params)).length > 0
  give(doc, [])
  const { id } = JSON.parse(doc.execute('text.add', params))
  give(doc, [])
  const { width } = JSON.parse(doc.execute('node.get', JSON.stringify({ id })))
  doc.free()
  return { width, waits }
}
if (process.argv[2] === 'first') {
  // Nothing in this engine has looked a font up before its first command.
  const [first, again] = [stored('\uc548\ub155\ud558\uc138\uc694'), stored('\uc548\ub155\ud558\uc138\uc694')]
  step('the first command of a new engine waits for its font and measures with it', first.waits && !again.waits && first.width === again.width, JSON.stringify([first, again]))
  process.exit(failed ? 1 : 0)
}

const others = ['Quarterly report', '\u4e2d\u6587', '\u3042\u30a2']
const latin = picture(others[0])
step('Latin text asks for no file', asked.length === 0, asked.join(', '))
const before = [latin, ...others.slice(1).map((text) => picture(text))]
step('Chinese and Japanese text ask for one file', asked.join() === CHINESE, asked.join(', '))
if (process.argv[2] === 'without-korean') {
  const boxes = ['\uc548', '\ub155'].map((text) => picture(text, [KOREAN]))
  step('without the Korean face each syllable is the same box', same(boxes[0], boxes[1]))
  process.stdout.write(`BOX ${boxes[0].toString('base64')}\n`)
  process.exit(failed ? 1 : 0)
}
const glyphs = ['\uc548', '\ub155'].map((text) => picture(text))
step('Korean text asks for the other', asked.join() === [CHINESE, KOREAN].join(), asked.join(', '))
// A file that could not be read is not asked for again, so the box is drawn by an engine of its own.
const { spawnSync } = await import('node:child_process')
const alone = spawnSync(process.execPath, [fileURLToPath(import.meta.url), 'without-korean'], { encoding: 'utf8', maxBuffer: 1 << 26 })
const box = Buffer.from(/^BOX (.*)$/m.exec(alone.stdout)?.[1] ?? '', 'base64')
step('without the Korean face each syllable is the same box', alone.status === 0 && box.length > 0)
step('with it each syllable is its own glyph', !same(glyphs[0], glyphs[1]) && !same(glyphs[0], box) && !same(glyphs[1], box))
const first = spawnSync(process.execPath, [fileURLToPath(import.meta.url), 'first'], { encoding: 'utf8' })
step('the first command of a new engine waits for its font and measures with it', first.status === 0, /\((.*)\)/.exec(first.stdout)?.[1])
const arabic = ['\u0645', '\u0631'].map((text) => picture(text))
step('Arabic text asks for its own', asked.join() === [CHINESE, KOREAN, ARABIC].join(), asked.join(', '))
step('each of its letters is its own glyph', !same(arabic[0], arabic[1]) && arabic.every((picture) => !same(picture, box)))
step('Latin, Chinese and Japanese text looks as it did', others.every((text, i) => same(picture(text), before[i])))

if (failed) {
  console.log(`${failed} failed`)
  process.exit(1)
}
