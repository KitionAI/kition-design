/** What is done with the chosen layers from a menu, a key or a button. */
import { toast } from '@kition/sdk/editor'
import type { Point } from '../canvas/geometry'
import { movedBy, take, type Taken } from '../canvas/gestures'
import { besides, laidOutBy, outermost, type Layer } from '../design/model'
import { together, type Visual } from '../visual'
import { activePage, addWords } from './add'
import type { Live } from './live'
import { choose } from './view'

/** The chosen layers, without those that lie in another of them. */
export const chosen = ({ design, view }: Visual): Layer[] => outermost(design, view.get().selected)
/** Those that may be moved or taken away by hand. */
export const free = (visual: Visual): Layer[] => chosen(visual).filter(({ locked }) => !locked)
const idsOf = (layers: readonly Layer[]): string[] => layers.map(({ id }) => id)
const told = (answer: Record<string, unknown> | null, key: 'id' | 'ids'): string[] => [answer?.[key] ?? []].flat() as string[]

export async function deleteChosen(visual: Visual): Promise<void> {
  const ids = idsOf(free(visual))
  if (ids.length) await visual.run('edit.delete', { ids })
}

export async function duplicateChosen(visual: Visual): Promise<void> {
  const layers = chosen(visual)
  if (!layers.length) return
  const page = activePage(visual)
  const by = Math.max(8, Math.round(Math.min(page?.size.width ?? 0, page?.size.height ?? 0) / 40))
  const ids = told(await visual.run('edit.duplicate', { ids: idsOf(layers), offset: { x: by, y: by } }), 'ids')
  if (ids.length) choose(visual.view, visual.design, ids)
}

export async function groupChosen(visual: Visual): Promise<void> {
  const layers = free(visual)
  // Those of one holder: a group lies in one page, frame or group.
  if (layers.length < 2 || layers.some(({ parent }) => parent !== layers[0]?.parent)) return
  const ids = told(await visual.run('arrange.group', { ids: idsOf(layers) }), 'id')
  if (ids.length) choose(visual.view, visual.design, ids)
}

export async function ungroupChosen(visual: Visual): Promise<void> {
  const ids = idsOf(free(visual).filter(({ kind }) => kind === 'group' || kind === 'frame'))
  if (!ids.length) return
  const inner = told(await visual.run('arrange.ungroup', { ids }), 'ids')
  if (inner.length) choose(visual.view, visual.design, inner)
}

export const ORDERS = ['bringToFront', 'bringForward', 'sendBackward', 'sendToBack'] as const
export type Order = (typeof ORDERS)[number]

export async function reorderChosen(visual: Visual, order: Order): Promise<void> {
  const layers = free(visual)
  const ids = idsOf(layers.filter(({ parent }) => parent === layers[0]?.parent))
  if (ids.length) await visual.run(`arrange.${order}`, { ids })
}

/** The lines layers are put in, by the parameter of `arrange.align` that says so. */
export const ALIGNMENTS = [
  { name: 'alignLeft', params: { horizontal: 'left' } },
  { name: 'alignCenter', params: { horizontal: 'center' } },
  { name: 'alignRight', params: { horizontal: 'right' } },
  { name: 'alignTop', params: { vertical: 'top' } },
  { name: 'alignMiddle', params: { vertical: 'center' } },
  { name: 'alignBottom', params: { vertical: 'bottom' } },
] as const
export type Alignment = (typeof ALIGNMENTS)[number]['name']

export async function alignChosen(visual: Visual, name: Alignment): Promise<void> {
  const ids = idsOf(free(visual))
  const how = ALIGNMENTS.find((one) => one.name === name)
  if (ids.length && how) await visual.run('arrange.align', { ids, ...how.params })
}

export async function distributeChosen(visual: Visual, axis: 'horizontal' | 'vertical'): Promise<void> {
  const ids = idsOf(free(visual))
  if (ids.length > 2) await visual.run('arrange.distribute', { ids, axis })
}

export async function setChosen(visual: Visual, look: Record<string, unknown>): Promise<void> {
  const ids = idsOf(chosen(visual))
  if (ids.length) await visual.run('layer.set', { ids, ...look })
}

export function selectAll(visual: Visual): void {
  const first = chosen(visual)[0]
  const beside = first ? besides(visual.design, first) : (activePage(visual)?.layers ?? [])
  choose(visual.view, visual.design, idsOf(beside.filter(({ hidden, locked }) => !hidden && !locked)))
}

/** The layer after or before the chosen one, for Tab. */
export function chooseNext(visual: Visual, by: 1 | -1): boolean {
  const first = chosen(visual)[0]
  const beside = (first ? besides(visual.design, first) : (activePage(visual)?.layers ?? [])).filter(({ hidden, locked }) => !hidden && !locked)
  if (!beside.length) return false
  const at = first ? beside.findIndex(({ id }) => id === first.id) : by > 0 ? -1 : 0
  const next = beside[(at + by + beside.length) % beside.length]
  if (next) choose(visual.view, visual.design, [next.id])
  return next !== undefined
}

/** Arrow keys one after another are one step to undo. */
let nudging: { live: Live; taken: readonly Taken[]; key: string; by: Point; timer: number } | null = null
const NUDGES_END = 800

export function endNudge(): void {
  if (nudging) window.clearTimeout(nudging.timer)
  nudging = null
}

export function nudge(visual: Visual, by: Point): boolean {
  const layers = free(visual)
  const [first] = layers
  if (!first) return false
  const holder = laidOutBy(visual.design, first)
  if (holder) {
    // In a row or a column an arrow changes the place among the others.
    const step = holder.direction === 'vertical' ? Math.sign(by.y) : Math.sign(by.x)
    const beside = besides(visual.design, first)
    const index = beside.findIndex(({ id }) => id === first.id) + step
    if (layers.length === 1 && step && index >= 0 && index < beside.length) void visual.run('layer.move', { ids: [first.id], index })
    return true
  }
  const key = idsOf(layers).join(' ')
  if (nudging?.key !== key) {
    endNudge()
    const view = visual.views.get(first.page)
    if (!view) return true
    nudging = { live: visual.live(), taken: take(visual.design, view, idsOf(layers)), key, by: { x: 0, y: 0 }, timer: 0 }
  }
  window.clearTimeout(nudging.timer)
  nudging.by = { x: nudging.by.x + by.x, y: nudging.by.y + by.y }
  nudging.timer = window.setTimeout(endNudge, NUDGES_END)
  const steps = movedBy(nudging.taken, nudging.by)
  if (steps.length) {
    const { command, params } = together(steps)
    nudging.live.put(command, params)
  }
  return true
}

/** The layers copied last, by the text that went to the system's clipboard with them. */
let held: { ids: readonly string[]; text: string; pastes: number } | null = null

/** Remembers the chosen layers for a paste. The text to put on the clipboard; `null` when none is chosen. */
export function copyChosen(visual: Visual): string | null {
  const layers = chosen(visual)
  if (!layers.length) return null
  const text = layers.map((layer) => layer.text ?? layer.name).join('\n')
  held = { ids: idsOf(layers), text, pastes: 0 }
  return text
}

/** Pastes the layers copied last, when `text` is what went with them; other words become a text. */
export async function pasteText(visual: Visual, text: string | null): Promise<void> {
  if (held && (text === null || text.replace(/\r\n?/g, '\n') === held.text)) return pasteLayers(visual)
  if (text?.trim()) await addWords(visual, text)
}

async function pasteLayers(visual: Visual): Promise<void> {
  const page = activePage(visual)
  if (!held || !page) return
  const layers = held.ids.flatMap((id) => visual.design.layers.get(id) ?? [])
  if (!layers.length) {
    toast.error(visual.t('paste.gone'))
    return
  }
  const elsewhere = layers[0]?.page !== page.id
  held.pastes += 1
  const by = elsewhere ? 0 : held.pastes * Math.max(8, Math.round(Math.min(page.size.width, page.size.height) / 40))
  const ids = told(await visual.run('edit.duplicate', { ids: idsOf(layers), offset: { x: by, y: by }, ...(elsewhere ? { parent: page.id } : {}) }), 'ids')
  if (ids.length) choose(visual.view, visual.design, ids)
}

