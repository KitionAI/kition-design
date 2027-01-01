// From web/ after pnpm engine. Measurements do not consume the engine's diagnostics.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { join } from 'node:path'
import { createServer } from 'vite'
import { DesignDocument, run, capture } from './measure/engine.mjs'
import { pages } from './measure/pages.mjs'
import { lettering, display } from './measure/lettering.mjs'
import { geometry } from './measure/geometry.mjs'
import { writeSheet } from './measure/sheet.mjs'

const [out = '../target/measure', only] = process.argv.slice(2)
const include = (set) => !only || only === set
const showcase = new URL('../../../kition-showcase/design/', import.meta.url)
const examples = [
  'autumn-market-poster', 'coffee-shop-opening', 'jazz-night-poster', 'meetup-invite-qr-code',
  'podcast-cover', 'reading-list-cover', 'spring-tea-festival-poster',
]

const server = await createServer({
  configFile: fileURLToPath(new URL('../vite.config.ts', import.meta.url)),
  server: { middlewareMode: true, hmr: false, ws: false }, appType: 'custom', logLevel: 'error',
})
const load = (name) => server.ssrLoadModule('/src/' + name + '.ts')
const [{ PRESETS }, { ready }, { composing }, { KIND_SIZES }] = await Promise.all([
  load('design/sizes'), load('make/ready'), load('make/plan'), load('make/kinds'),
]).finally(() => server.close())
const sizes = ['portrait', 'square', 'story', 'poster', 'article', 'link', 'video', 'banner']
  .map((name) => PRESETS.find((one) => one.name === name))

const rows = []
mkdirSync(join(out, 'pages'), { recursive: true })
function measure(doc, { set, name, damage, words }) {
  try {
    const id = run(doc, 'file.inspect').pages[0].id
    const original = capture(doc, id)
    function record(size, page, needsReview) {
      const file = 'pages/' + [set, name, size].join('-') + '.png'
      if (rows.some((row) => row.file === file)) throw new Error('Duplicate page ' + file)
      writeFileSync(join(out, file), page.png)
      const findings = [...lettering(doc, original, page, words), ...geometry(original, page)]
      const failures = findings.filter((one) => !one.review)
      const warnings = findings.filter((one) => one.review)
      rows.push({ set, name, size, file, ...page.size, display: display(page.size), needsReview, findings: failures, warnings })
      return failures
    }
    const baseline = record('original', original)
    for (const size of sizes) {
      const answer = run(doc, 'page.adapt', { id, name: size.name, width: size.width, height: size.height })
      record(size.name, capture(doc, answer.id), answer.needsReview)
    }
    if (damage) {
      if (baseline.length) throw new Error('Damage needs a clean original')
      damage.apply(doc)
      const failures = record('damaged', capture(doc, id))
      if (!failures.some((one) => one.rule === damage.rule)) throw new Error('Missed damage to ' + damage.rule)
    }
    console.log(set, name)
  } catch (error) {
    throw new Error([set, name, error.message].join(' '), { cause: error })
  } finally {
    doc.free()
  }
}

if (include('showcase')) {
  for (const name of examples) {
    const file = readFileSync(new URL(name + '/' + name + '.kdesign', showcase))
    measure(DesignDocument.open(name + '.kdesign', file), { set: 'showcase', name })
  }
}
for (const language of ['en', 'zh']) {
  const set = 'ready-' + language
  if (!include(set)) continue
  for (const plan of ready(language).filter(({ kind }) => !['card', 'logo'].includes(kind))) {
    const size = KIND_SIZES[plan.kind]
    const doc = DesignDocument.create('Ready.kdesign', size.width, size.height)
    const { command, params } = composing(plan, 'page:page', language, size)
    run(doc, command, params)
    measure(doc, { set, name: [plan.kind, plan.arrangement, plan.look.id].join('-'), words: Object.values(plan.words).flat() })
  }
}
for (const page of pages.filter(({ set }) => include(set))) {
  const doc = DesignDocument.create('Control.kdesign', page.width, page.height)
  page.draw(doc)
  measure(doc, page)
}
if (!rows.length) throw new Error('Unknown set ' + only)
writeFileSync(join(out, 'results.json'), JSON.stringify(rows, null, 2) + '\n')
writeSheet(out, rows)
for (const [set, entries] of Map.groupBy(rows, (row) => row.set)) {
  const score = (sample) => sample.filter((row) => !row.findings.length).length + '/' + sample.length
  const versions = entries.filter((row) => sizes.some(({ name }) => name === row.size))
  console.log(set, 'originals', score(entries.filter((row) => row.size === 'original')), 'adapted', score(versions),
    'flagged without review', versions.filter((row) => !row.needsReview && row.findings.length).length)
}
