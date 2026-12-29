/**
 * How large words can be in a place. The engine sets them; this only guesses how wide they come out, to
 * choose a size and where a title breaks before anything is drawn.
 */

export const isWide = (text: string): boolean => /[\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]/.test(text)

/** How wide the letters of a font are, against a font of usual width. */
const WIDTHS: Readonly<Record<string, number>> = { 'Smiley Sans': 0.84, 'Ma Shan Zheng': 0.94, 'Bricolage Grotesque': 0.97, Lora: 0.98, 'Source Serif 4': 0.95, Inter: 1.02, 'JetBrains Mono': 1.1 }

/** How wide a line is, in parts of its font size. */
export function widthOf(line: string, font = '', spacing = 0): number {
  let width = 0
  for (const letter of line) {
    if (isWide(letter)) width += 1
    else if (/[\u3000-\u303f]/.test(letter)) width += 1
    else if (/[ .,:;'|!iIjl()[\]·]/.test(letter)) width += 0.31
    else if (/[mwMW@%]/.test(letter)) width += 0.9
    else if (/[A-Z&¥$€£]/.test(letter)) width += 0.68
    else if (/[0-9]/.test(letter)) width += 0.6
    else if (/[ftr\-–"]/.test(letter)) width += 0.42
    else width += 0.56
    width += spacing
  }
  return width * (WIDTHS[font] ?? 1)
}

/** The words of a line that has no spaces between them, each with the marks after it. */
function wordsIn(line: string): string[] {
  const words: string[] = []
  for (const { segment } of new Intl.Segmenter('zh', { granularity: 'word' }).segment(line)) {
    if (words.length && /^[\p{P}\s]+$/u.test(segment)) words[words.length - 1] += segment
    else words.push(segment)
  }
  return words
}

/** The ways to set a title in up to `most` lines, broken between words. One with breaks of its own keeps them. */
function broken(text: string, most: number): string[][] {
  const own = text.split('\n').map((line) => line.trim()).filter(Boolean)
  const wide = isWide(text)
  if (own.length > 1) return own.length <= most ? [own] : [own, [own.join(wide ? '' : ' ')]]
  const line = own[0] ?? ''
  const ways: string[][] = [[line]]
  const pieces = wide ? wordsIn(line) : line.split(/\s+/)
  const glue = wide ? '' : ' '
  for (let count = 2; count <= Math.min(most, pieces.length); count += 1) {
    const each = widthOf(line) / count
    const lines: string[] = []
    let now = ''
    for (const [at, piece] of pieces.entries()) {
      const longer = now ? now + glue + piece : piece
      const enough = Math.abs(widthOf(longer) - each) > Math.abs(widthOf(now) - each)
      if (now && lines.length < count - 1 && (enough || pieces.length - at <= count - 1 - lines.length)) {
        lines.push(now.trim())
        now = piece
      } else now = longer
    }
    lines.push(now.trim())
    // A line of one Chinese letter looks like a mistake.
    if (!wide || lines.every((one) => widthOf(one) >= 1.9)) ways.push(lines)
  }
  return ways
}

export type Room = { width: number; height: number; font: string; spacing: number; lines?: number; most?: number; letterSpacing?: number }

/** The words with their breaks, as large as the room lets them be. */
export function setIn(text: string, { width, height, font, spacing, lines = 3, most = Infinity, letterSpacing = 0 }: Room): { text: string; size: number } {
  let best = { text, size: 0 }
  for (const way of broken(text, lines)) {
    const widest = Math.max(0.5, ...way.map((line) => widthOf(line, font, letterSpacing)))
    const size = Math.min((width * 0.97) / widest, height / (way.length * spacing), most)
    // One line more has to be worth it.
    if (size > best.size * 1.06) best = { text: way.join('\n'), size }
  }
  return { text: best.text, size: Math.max(8, Math.round(best.size)) }
}

/** How many lines `text` takes at a size in a width. */
export const linesAt = (text: string, size: number, width: number, font = ''): number => text.split('\n').reduce((sum, line) => sum + Math.max(1, Math.ceil((widthOf(line, font) * size) / width)), 0)
