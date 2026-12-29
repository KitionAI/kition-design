/** A plan, which says what and how, as the commands that make it a page. */
import type { Step } from '../openDesign'
import type { Size } from '../design/model'
import { Board, type Picture } from './board'
import { arrangementOf, type Kind } from './kinds'
import { PAINT_NAMES, PAINTS, type Look, type Paint } from './looks'
import type { Words } from './words'

/** One design before it is drawn: words, a look and an arrangement, each of which can be changed alone. */
export type Plan = { kind: Kind; arrangement: string; look: Look; words: Words; mark?: string; size?: Size; picture?: Picture }

export type Place = {
  page: string
  size: Size
  language: 'en' | 'zh'
  /** The brand colors the design has already; new ones are added without them. */
  paints: Readonly<Record<Paint, string>> | null
  /** The design has other pages with these colors: they stay as they are. */
  keepColors?: boolean
  /** Layers and pages that go first. */
  replaces?: readonly string[]
  /** How many steps are run before these. */
  before?: number
}

/** The commands that put `plan` on a page, as one step to undo. */
export function stepsFor(plan: Plan, { page, size, language, paints, keepColors = false, replaces = [], before = 0 }: Place): Step[] {
  const arrangement = arrangementOf(plan.arrangement)
  if (!arrangement) return []
  const steps: Step[] = replaces.length ? [{ command: 'edit.delete', params: { ids: replaces } }] : []
  const swatches = {} as Record<Paint, string>
  for (const paint of PAINTS) {
    const color = { rgb: plan.look.colors[paint] }
    const there = paints?.[paint]
    if (there) {
      swatches[paint] = there
      if (!keepColors) steps.push({ command: 'swatch.set', params: { id: there, color } })
    } else {
      swatches[paint] = `$${before + steps.length}`
      steps.push({ command: 'swatch.add', params: { name: PAINT_NAMES[language][paint], color } })
    }
  }
  const board = new Board({ page, size, look: plan.look, words: plan.words, swatches, language, picture: plan.picture, after: before + steps.length })
  arrangement.draw(board, plan.mark)
  return [...steps, ...board.steps]
}
