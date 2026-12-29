// Draws what the kit arranges, for a person to look at: node tests/look.mjs <folder> [kind, arrangement, `far` or `all`] [zh or en]. Needs `pnpm engine`.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createServer } from 'vite'

const web = new URL('../', import.meta.url)
const [out = '../target/look', only, spoken] = process.argv.slice(2)
const { default: init, DesignDocument } = await import(new URL('public/engine/kition_design_kit.js', web).href)
await init({ module_or_path: readFileSync(new URL('public/engine/kition_design_kit_bg.wasm', web)) })
for (const { path, sha256 } of JSON.parse(readFileSync(new URL('public/resources.lock.json', web), 'utf8')).files) {
  const [ending] = path.match(/\.\w+$/) ?? ['']
  if (ending !== '.txt') DesignDocument.addPackageResource(path, readFileSync(new URL(`public/resources/fonts/${sha256}${ending}`, web)))
}
const server = await createServer({ configFile: new URL('vite.config.ts', web).pathname, server: { middlewareMode: true, hmr: false, ws: false }, appType: 'custom', logLevel: 'error' })
const { stepsFor } = await server.ssrLoadModule('/src/make/build.ts')
const { ready } = await server.ssrLoadModule('/src/make/ready.ts')
const { KIND_SIZES } = await server.ssrLoadModule('/src/make/kinds.ts')
mkdirSync(out, { recursive: true })
const said = []
const drawn = (doc) => {
  const answer = JSON.parse(doc.execute('file.render', JSON.stringify({ target: { objectId: 'page:page' } })))
  return answer.data ?? answer.base64 ?? answer.png
}
/** A picture to put under words: a design of the kit itself. */
const PICTURE = (() => {
  const doc = DesignDocument.create('Picture.kdesign', 1200, 1200)
  const plan = { ...ready('en').find(({ arrangement }) => arrangement === 'hills'), words: { title: ' ' } }
  doc.execute('edit.steps', JSON.stringify({ steps: stepsFor(plan, { page: 'page:page', size: { width: 1200, height: 1200 }, language: 'en', paints: null }) }))
  return drawn(doc)
})()
/** Every arrangement of pages on sizes far from its own. */
const FAR = [[1080, 1920], [1080, 1080], [1200, 630], [900, 383], [1500, 500], [800, 2000]]
const pictured = (language) => ['photo', 'gallery'].map((arrangement) => ({ ...ready(language)[0], arrangement, picture: { data: PICTURE, mimeType: 'image/png' } }))
const far = (language) => [...new Map([...pictured(language), ...ready(language).filter(({ arrangement }) => !/^(card|logo)/.test(arrangement))].map((plan) => [plan.arrangement, plan])).values()].flatMap((plan) => FAR.map(([width, height]) => ({ ...plan, size: { width, height } })))
for (const language of spoken ? [spoken] : ['zh', 'en']) {
  for (const [at, plan] of (only === 'far' ? far : ready)(language).entries()) {
    if (only && only !== 'far' && only !== 'all' && plan.kind !== only && plan.arrangement !== only) continue
    const size = plan.size ?? KIND_SIZES[plan.kind]
    const name = `${language}-${plan.kind}-${String(at).padStart(2, '0')}-${plan.arrangement}-${plan.look.id}`
    const doc = DesignDocument.create('Look.kdesign', size.width, size.height)
    try {
      doc.execute('edit.steps', JSON.stringify({ steps: stepsFor(plan, { page: 'page:page', size, language, paints: null }) }))
      writeFileSync(join(out, `${name}.png`), Buffer.from(drawn(doc), 'base64'))
      const found = JSON.parse(doc.agentCheck?.() ?? doc.check())
      for (const one of Array.isArray(found) ? found : (found.diagnostics ?? [])) if (one.severity !== 'info') said.push(`${name}: ${one.severity} ${one.code} ${one.message}`)
    } catch (error) {
      said.push(`${name}: FAILED ${error?.message ?? error}`)
    }
    doc.free()
  }
}
await server.close()
console.log(said.join('\n') || 'nothing to say')
