import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { PNG } from 'pngjs'

const sizes = ['original', 'portrait', 'square', 'story', 'poster', 'article', 'link', 'video', 'banner', 'damaged']
const cell = 180
const pass = Buffer.from([16, 117, 100, 255])
const fail = Buffer.from([190, 55, 35, 255])

// Fit each page without stretching or cropping. Average the source pixels in each
// thumbnail pixel so thin lines survive, compositing transparent areas over white.
function thumbnail(sheet, page, left, top, failed) {
  const { width, height, data } = page
  const scale = Math.min(1, (cell - 24) / Math.max(width, height))
  const w = Math.max(1, Math.round(width * scale))
  const h = Math.max(1, Math.round(height * scale))
  const x0 = left + Math.floor((cell - w) / 2)
  const y0 = top + Math.floor((cell - h) / 2)
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const right = Math.floor((x + 1) * width / w)
      const bottom = Math.floor((y + 1) * height / h)
      let r = 0, g = 0, b = 0, count = 0
      for (let v = Math.floor(y * height / h); v < bottom; v++) {
        for (let u = Math.floor(x * width / w); u < right; u++) {
          const i = (v * width + u) * 4
          const alpha = data[i + 3]
          r += (255 - data[i]) * alpha
          g += (255 - data[i + 1]) * alpha
          b += (255 - data[i + 2]) * alpha
          count += 255
        }
      }
      const at = ((y0 + y) * sheet.width + x0 + x) * 4
      sheet.data[at] = 255 - Math.round(r / count)
      sheet.data[at + 1] = 255 - Math.round(g / count)
      sheet.data[at + 2] = 255 - Math.round(b / count)
    }
  }
  const radius = failed ? 22 : 6
  for (let y = cell - 8; y < cell - 5; y++) {
    const middle = (top + y) * sheet.width + left + cell / 2
    sheet.data.fill(failed ? fail : pass, 4 * (middle - radius), 4 * (middle + radius))
  }
}

const escape = (text) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;')

function caption({ name, size, file, findings, warnings, needsReview }) {
  const link = file.split('/').map(encodeURIComponent).join('/')
  const review = needsReview ? ' · review' : ''
  const details = [...findings, ...warnings].map(({ rule, detail }) => `<p><b>${escape(rule)}</b> ${escape(detail)}</p>`).join('')
  const count = findings.length ? findings.length + ' flagged' : 'Check crop'
  const status = details ? `<details><summary>${count}${review}</summary>${details}</details>` : `Pass${review}`
  return `<td><a href="${link}"><img src="${link}" alt="${escape(name)} (${size})" loading="lazy"></a>${status}</td>`
}

export function writeSheet(out, rows) {
  const html = [`<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Page measurements</title>
<style>
body{font:14px/1.4 system-ui;color:#182630;background:#eef0f2;margin:1rem;--side:clamp(8rem,9vw,14rem)}
table{border-spacing:0}th,td{padding:.5rem;vertical-align:top;border-bottom:1px solid #c6ced3}
th{position:sticky;background:#eef0f2}thead th{top:0;z-index:1}th:first-child{left:0;width:8rem;overflow-wrap:anywhere;text-align:left}
thead th:first-child{z-index:2}td{text-align:center;color:#107564}img{display:block;width:var(--side);height:var(--side);object-fit:contain;margin-bottom:.5rem}
summary{cursor:pointer;color:#be3723}p{max-width:42rem}details p{width:var(--side);text-align:left;overflow-wrap:anywhere;color:#182630}
</style>
<h1>Page measurements</h1>
<p>Open a page at full size or expand its findings. “Review” is the kit’s own flag.
In the PNGs a short teal line means pass and a long red line marks a page with findings.</p>`]
  for (const [set, group] of Map.groupBy(rows, (row) => row.set)) {
    const designs = Map.groupBy(group, (row) => row.name)
    const columns = sizes.filter((size) => group.some((row) => row.size === size))
    const sheet = new PNG({ width: columns.length * cell, height: designs.size * cell })
    sheet.data.fill(Buffer.from([238, 240, 242, 255]))
    html.push(`<h2>${escape(set)} · <a href="${set}.png">PNG</a></h2><table><thead><tr><th>Design</th>`)
    for (const size of columns) html.push(`<th>${size}</th>`)
    html.push('</tr></thead><tbody>')
    let top = 0
    for (const [name, versions] of designs) {
      html.push(`<tr><th scope="row">${escape(name)}</th>`)
      for (const [index, size] of columns.entries()) {
        const row = versions.find((one) => one.size === size)
        if (row) thumbnail(sheet, PNG.sync.read(readFileSync(join(out, row.file))), index * cell, top, row.findings.length > 0)
        html.push(row ? caption(row) : '<td></td>')
      }
      html.push('</tr>')
      top += cell
    }
    html.push('</tbody></table>')
    writeFileSync(join(out, `${set}.png`), PNG.sync.write(sheet))
  }
  writeFileSync(join(out, 'index.html'), html.join('\n') + '\n</html>\n')
}
