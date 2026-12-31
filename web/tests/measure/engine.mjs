import { readFileSync } from 'node:fs'
import { PNG } from 'pngjs'
import init, { DesignDocument } from '../../public/engine/kition_design_kit.js'

const file = (path) => readFileSync(new URL('../../public/' + path, import.meta.url))
await init({ module_or_path: file('engine/kition_design_kit_bg.wasm') })
for (const { path, sha256 } of JSON.parse(file('resources.lock.json')).files) {
  const ext = path.slice(path.lastIndexOf('.'))
  if (ext !== '.txt') DesignDocument.addPackageResource(path, file('resources/fonts/' + sha256 + ext))
}

export { DesignDocument }
export const run = (doc, command, params = {}) => JSON.parse(doc.execute(command, JSON.stringify(params)))

export function capture(doc, id) {
  const page = run(doc, 'file.inspect').pages.find((one) => one.id === id)
  const layers = []
  function visit(items) {
    for (const item of items ?? []) {
      if (item.hidden) continue
      const layer = { ...item, ...run(doc, 'layer.get', { id: item.id }) }
      layers.push(layer)
      visit(item.layers)
    }
  }
  visit(page.layers)
  const png = Buffer.from(run(doc, 'file.render', { target: { objectId: id } }).png, 'base64')
  return { id, size: page.size, layers, png, image: PNG.sync.read(png) }
}
