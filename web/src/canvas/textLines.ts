/** Where the letters of a text lie in its box, as the engine laid them out, and what lies under a point of it. */
import type { Point } from './geometry'

export type TextLine = { start: number; end: number; left: number; top: number; width: number; height: number; stops: readonly number[] }
/** `top`: how far below the box's top the words begin. */
export type TextLines = { top: number; lines: readonly TextLine[] }
export type Spot = { x: number; y: number; height: number }

/** The line a caret before character `at` is on: the later one where a line was broken. */
export function lineOf({ lines }: TextLines, at: number): number {
  let found = 0
  lines.forEach((line, index) => {
    if (line.start <= at) found = index
  })
  return found
}

/** The last place for a caret on a line: before what ends it. */
export function endOf({ lines }: TextLines, index: number, text: readonly string[]): number {
  const line = lines[index]
  if (!line) return 0
  return line.end > line.start && text[line.end - 1] === '\n' ? line.end - 1 : line.end
}

const stopAt = (line: TextLine, at: number): number => line.stops[at - line.start] ?? line.left + line.width

export function caretAt(told: TextLines, at: number): Spot | null {
  const line = told.lines[lineOf(told, at)]
  return line ? { x: stopAt(line, at), y: told.top + line.top, height: line.height } : null
}

/** The place for a caret nearest to `x` on a line. */
export function nearestOn(told: TextLines, index: number, x: number, text: readonly string[]): number {
  const line = told.lines[index]
  if (!line) return 0
  let best = line.start
  // A caret after the last letter of a line that was broken would be shown on the next: the one before it is this line's last.
  const last = Math.max(line.start, endOf(told, index, text) - (told.lines[index + 1]?.start === endOf(told, index, text) ? 1 : 0))
  for (let at = line.start; at <= last; at += 1) if (Math.abs(stopAt(line, at) - x) < Math.abs(stopAt(line, best) - x)) best = at
  return best
}

/** The place for a caret nearest to a point of the box. */
export function placeUnder(told: TextLines, { x, y }: Point, text: readonly string[]): number {
  let index = 0
  told.lines.forEach((line, at) => {
    if (told.top + line.top <= y) index = at
  })
  return nearestOn(told, index, x, text)
}

/** The boxes behind the characters from `from` to `to`, one for each line. */
export function boxesOf(told: TextLines, from: number, to: number): { x: number; y: number; width: number; height: number }[] {
  return told.lines.flatMap((line) => {
    const [start, end] = [Math.max(from, line.start), Math.min(to, line.end)]
    if (start >= end) return []
    const [one, other] = [stopAt(line, start), end >= line.end ? line.left + line.width : stopAt(line, end)]
    // The end of a line without letters is seen too.
    return [{ x: Math.min(one, other), y: told.top + line.top, width: Math.max(Math.abs(other - one), line.height / 6), height: line.height }]
  })
}

/** The word at a character. */
export function wordAt(text: string, at: number): readonly [number, number] {
  let start = 0
  for (const { segment } of new Intl.Segmenter(undefined, { granularity: 'word' }).segment(text)) {
    const end = start + [...segment].length
    if (at < end) return [start, end]
    start = end
  }
  return [start, start]
}
