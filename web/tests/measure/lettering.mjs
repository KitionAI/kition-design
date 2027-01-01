// Measure the actual lettering, including the background under the last letters of a line.
import { PNG } from 'pngjs'
import jsQR from 'jsqr'
import names from '../../../crates/engine/model/data/names.json' with { type: 'json' }
import { run } from './engine.mjs'

const text = (page) => page.layers.filter((layer) => layer.kind === 'text' && layer.drawn.text.trim())
const follows = (layer) => layer.source ?? layer.id
// A wrapped sentence can span several text layers. Keep repetitions, case, digits and
// punctuation, including Han characters separated by a new line on just one size.
const counters = Object.values(names.count)
const copy = (page) => text(page)
  .filter(({ name, drawn }) => !(counters.includes(name) && /^\d+$/.test(drawn.text)))
  .map((layer) => layer.drawn.text)

export function changedWords(given, actual) {
  const tokens = (lines) => lines.join(' ').replace(/\p{Script=Han}/gu, ' $& ').match(/[\p{L}\p{M}\p{N}]+|[^\s]/gu) ?? []
  const counts = new Map()
  for (const token of tokens(given)) counts.set(token, (counts.get(token) ?? 0) + 1)
  for (const token of tokens(actual)) counts.set(token, (counts.get(token) ?? 0) - 1)
  return Array.from(counts).filter(([, n]) => n !== 0)
    .map(([token, n]) => (n > 0 ? 'Missing ' : 'Extra ') + JSON.stringify(token) + (Math.abs(n) > 1 ? ' × ' + Math.abs(n) : ''))
}

const largest = (layers) => layers.reduce((a, b) => a.drawn.fontSize >= b.drawn.fontSize ? a : b)
const decode = (bytes) => PNG.sync.read(Buffer.from(bytes, 'base64'))

// Measure a cover at half resolution, a print poster in points and a social post on a phone.
export function display({ width, height }) {
  if (width === 842 && height === 1191) return 842
  return width > height ? width / 2 : 360
}

const linear = Array.from({ length: 256 }, (_, n) => {
  const c = n / 255
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
})
const luminance = (data, i) => 0.2126 * linear[data[i]] + 0.7152 * linear[data[i + 1]] + 0.0722 * linear[data[i + 2]]
const contrast = (a, b) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)

// Transparent text keeps its layout slot. Restore the source before making another size.
function withoutWords(doc, id, layers) {
  run(doc, 'layer.set', { ids: layers.map((one) => one.id), opacity: 0 })
  try {
    return decode(run(doc, 'file.render', { target: { objectId: id } }).png)
  } finally {
    if (!run(doc, 'edit.undo').done) throw new Error('Could not restore the lettering')
  }
}

// A mask obtained separately from the layer finds ink even when the final image
// contains no trace of it. Inspect opaque interiors to avoid antialiased edges.
function ink(doc, image, behind, layer, threshold) {
  const mask = decode(run(doc, 'file.export', { ids: [layer.id], format: 'png', background: 'transparent' }).base64)
  const { width, height, data } = image
  const left = Math.round(layer.bounds.x)
  const top = Math.round(layer.bounds.y)
  let margin = Infinity
  // Also inspect short stretches, so one disappearing word on a long line is not averaged away.
  const side = Math.max(1, Math.ceil(layer.drawn.fontSize * 2))
  const columns = Math.ceil(mask.width / side)
  const cells = new Map()
  const all = { count: 0, lost: 0, faint: 0 }
  let least = Infinity
  for (let y = 0; y < mask.height; y++) {
    for (let x = 0; x < mask.width; x++) {
      const i = 4 * (y * mask.width + x)
      if (mask.data[i + 3] < 224) continue
      const key = Math.floor(y / side) * columns + Math.floor(x / side)
      if (!cells.has(key)) cells.set(key, { count: 0, lost: 0, faint: 0 })
      const cell = cells.get(key)
      all.count++
      cell.count++
      const px = left + x
      const py = top + y
      const edge = Math.min(px, py, width - px - 1, height - py - 1)
      margin = Math.min(margin, edge)
      if (edge < 0) {
        all.lost++
        cell.lost++
        continue
      }
      const j = 4 * (py * width + px)
      const background = luminance(behind.data, j)
      const ratio = contrast(luminance(mask.data, i), background)
      least = Math.min(least, ratio)
      if (ratio < threshold) {
        all.faint++
        cell.faint++
      }
      if (contrast(luminance(data, j), background) < 1.1) {
        all.lost++
        cell.lost++
      }
    }
  }
  const local = Array.from(cells.values()).filter((cell) => cell.count >= 16)
  const invisible = !all.count || all.lost > all.count * 0.05 || local.some((cell) => cell.lost > cell.count / 2)
  const low = all.faint > all.count * 0.02 || local.some((cell) => cell.faint > cell.count / 2)
  return { margin, invisible, low, least }
}

function scan(doc, original, page, scale) {
  const found = []
  for (const code of original.layers.filter((layer) => layer.kind === 'code')) {
    const current = page.layers.find((one) => follows(one) === code.id)
    if (current) {
      const image = decode(run(doc, 'file.render', { target: { objectId: current.id }, scale }).png)
      const read = jsQR(new Uint8ClampedArray(image.data), image.width, image.height)
      if (read?.data === code.text) continue
    }
    found.push({ rule: 'shape', detail: code.name + ' QR payload could not be read at display size' })
  }
  return found
}

export function lettering(doc, original, page, given = copy(original)) {
  const scale = display(page.size) / page.size.width
  const findings = scan(doc, original, page, scale)
  const add = (rule, detail) => findings.push({ rule, detail })
  const changed = changedWords(given, copy(page))
  if (changed.length) add('words', changed.join(', '))
  const layers = text(page)
  if (!layers.length) return findings
  const heading = largest(text(original))
  const now = layers.find((layer) => follows(layer) === heading.id)
  const relativeTop = (item, sheet) => item.bounds.y / sheet.size.height
  if (!now || now.drawn.fontSize < largest(layers).drawn.fontSize ||
      Math.abs(relativeTop(heading, original) - relativeTop(now, page)) >= 0.3) {
    add('heading', heading.name + ' lost priority or moved by at least 30% of the page height')
  }
  const behind = withoutWords(doc, page.id, layers)
  const room = 0.04 * Math.min(page.size.width, page.size.height)
  for (const layer of layers) {
    const name = layer.name
    const size = layer.drawn.fontSize * scale
    if (size < 12) add('readable', name + ' is ' + size.toFixed(1) + ' at display size')
    const threshold = layer === now ? 3 : 4.5
    const { margin, invisible, low, least } = ink(doc, page.image, behind, layer, threshold)
    if (margin < room) add('margins', name + ' leaves ' + margin + ' points, needs ' + Math.ceil(room))
    if (invisible || layer.drawn.textHeight > layer.frame.height + 1) add('visibility', name + ' has missing or overflowing ink')
    if (low) add('contrast', name + ' reaches ' + least.toFixed(2) + ' to 1, needs ' + threshold + ' to 1')
  }
  return findings.filter(({ rule, detail }, i) => findings.findIndex((one) => one.rule === rule && one.detail === detail) === i)
}
