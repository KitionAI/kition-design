// Compare what was drawn against its source. A resized layer follows its source by id.
// The in-place damage probes keep the original ids.
const follows = (layer) => layer.source ?? layer.id

// A painted band can be one layer, or adjacent pieces in the same row or column.
// Measure in page coordinates. A stretched container says nothing about its contents.
function rowGaps({ layers, size }, originals = new Map()) {
  const gaps = new Map()
  const byId = new Map(layers.map((layer) => [layer.id, layer]))
  for (const [axis, length, other, breadth] of [['x', 'width', 'y', 'height'], ['y', 'height', 'x', 'width']]) {
    const rows = new Map()
    for (const layer of layers) {
      const fill = layer.drawn?.fill
      if (!['shape', 'image'].includes(layer.kind) && !(layer.kind === 'frame' && fill && !fill.none)) continue
      const box = layer.bounds
      let start = box[axis]
      let end = start + box[length]
      for (let parent = byId.get(layer.parent); parent; parent = byId.get(parent.parent)) {
        if (!(parent.clip ?? originals.get(parent.source)?.clip)) continue
        start = Math.max(start, parent.bounds[axis])
        end = Math.min(end, parent.bounds[axis] + parent.bounds[length])
      }
      if (end <= Math.max(0, start) || start >= size[length] || box[other] >= size[breadth] || box[other] + box[breadth] <= 0) continue
      // Separate a full-width background from any row of tiles on top.
      const whole = start <= 1 && end >= size[length] - 1
      const key = [layer.parent, Math.round(box[other]), Math.round(box[breadth]), whole].join('/')
      if (!rows.has(key)) rows.set(key, [])
      rows.get(key).push({ start, end, layer })
    }
    for (const row of rows.values()) {
      let reach = 0
      let gap = 0
      for (const { start, end } of row.sort((a, b) => a.start - b.start)) {
        gap = Math.max(gap, start - reach)
        reach = Math.max(reach, end)
      }
      gap = Math.max(gap, size[length] - reach)
      for (const { layer } of row) {
        if (!gaps.has(layer.id)) gaps.set(layer.id, [])
        gaps.get(layer.id).push(gap)
      }
    }
  }
  return gaps
}

// Sample a 24 × 24 grid of cells. A cell has detail if nearby samples differ by
// at least a tenth of one channel. This counts marks and lettering over a flat
// background and does not count a slow gradient as a page full of content.
function detailByRegion({ width, height, data }) {
  const cells = new Uint8Array(24 * 24)
  const at = (x, y) => 4 * (Math.floor((y + 0.5) * height / 192) * width + Math.floor((x + 0.5) * width / 192))
  const changed = (a, b) => {
    for (let c = 0; c < 4; c++) if (Math.abs(data[a + c] - data[b + c]) >= 26) return true
    return false
  }
  for (let y = 0; y < 192; y++) {
    for (let x = 0; x < 192; x++) {
      const cell = Math.floor(y / 8) * 24 + Math.floor(x / 8)
      if (cells[cell]) continue
      const here = at(x, y)
      if ((x && changed(here, at(x - 1, y))) || (y && changed(here, at(x, y - 1)))) cells[cell] = 1
    }
  }
  const share = (left, top, w, h) => {
    let count = 0
    for (let y = top; y < top + h; y++) for (let x = left; x < left + w; x++) count += cells[y * 24 + x]
    return count / (w * h)
  }
  return {
    left: share(0, 0, 8, 24), right: share(16, 0, 8, 24), top: share(0, 0, 24, 8), bottom: share(0, 16, 24, 8),
    'top left': share(0, 0, 8, 8), 'top right': share(16, 0, 8, 8), 'bottom left': share(0, 16, 8, 8), 'bottom right': share(16, 16, 8, 8),
  }
}

const ratio = (layer) => layer.frame.width / layer.frame.height

const percent = (fraction) => Math.round(100 * fraction) + '%'

export function geometry(original, page) {
  const findings = []
  const before = rowGaps(original)
  const after = rowGaps(page, new Map(original.layers.map((layer) => [layer.id, layer])))
  const copies = new Map(page.layers.map((layer) => [follows(layer), layer]))
  const short = []
  const flattened = []
  const cropped = []
  for (const layer of original.layers) {
    const copy = copies.get(layer.id)
    // An arrangement may turn a row into a column. It must still go edge to edge.
    // A layer spanning both directions must keep both. Allow one point for rounding.
    const prior = before.get(layer.id) ?? []
    const current = after.get(copy?.id) ?? []
    const reaches = (gap) => gap <= 1
    if (prior.filter(reaches).length > current.filter(reaches).length && (copy || original.id === page.id)) {
      const gap = current.find((value, axis) => reaches(prior[axis]) && !reaches(value))
      short.push(`${layer.name} (${gap ? Number(gap.toFixed(1)) + ' pt gap' : 'missing'})`)
    }
    // Local frames avoid treating a rotation as a change of proportions.
    // Pictures are cropped uniformly, so a new frame merits a look. QR codes
    // are fitted within the frame and tested by decoding the rendered pixels.
    const circle = layer.geometry?.preset === 'ellipse' && Math.abs(ratio(layer) - 1) <= 0.01
    if (!copy || (!circle && layer.kind !== 'image') || Math.abs(ratio(copy) / ratio(layer) - 1) <= 0.01) continue
    const detail = `${layer.name} frame changed from ${ratio(layer).toFixed(2)} to ${ratio(copy).toFixed(2)}`
    if (circle) flattened.push(detail)
    else cropped.push(detail)
  }
  if (short.length) findings.push({ rule: 'across', detail: 'No longer edge to edge, ' + short[0] + (short.length > 1 ? ` and ${short.length - 1} more` : '') })
  if (flattened.length) findings.push({ rule: 'shape', detail: flattened.join(', ') })
  if (cropped.length) findings.push({ rule: 'shape', detail: cropped.join(', '), review: true })
  const from = detailByRegion(original.image)
  const to = detailByRegion(page.image)
  const empty = Object.keys(from).filter((part) => from[part] >= 0.125 && to[part] <= 0.08 && to[part] <= from[part] / 3)
  if (empty.length) {
    const loss = empty.map((part) => `${part} from ${percent(from[part])} to ${percent(to[part])}`)
    findings.push({ rule: 'balance', detail: 'Detail fell in the ' + loss.join(', ') })
  }
  return findings
}
