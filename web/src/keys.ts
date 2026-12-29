/** What a key does on the canvas; the engine's shortcuts are the frame's. */
import type { KeyboardEvent } from 'react'
import { isMac } from '@kition/base/editor'
import { chooseNext, chosen, deleteChosen, nudge, selectAll } from './view/actions'
import { TOOL_KEYS } from './menus'
import { choose, type Tool } from './view/view'
import type { OpenDesign } from './openDesign'

const ARROWS: Readonly<Record<string, readonly [number, number]>> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }

/** Whether the key was one of the canvas's. `show`: brings what is chosen into view. */
export function canvasKey(openDesign: OpenDesign, event: KeyboardEvent<HTMLElement>, show: () => void): boolean {
  if (event.defaultPrevented) return false
  const { view, design, readOnly } = openDesign
  const main = isMac() ? event.metaKey : event.ctrlKey
  const { key, shiftKey } = event
  if (main) {
    if (key.toLowerCase() !== 'a' || shiftKey || event.altKey) return false
    selectAll(openDesign)
    return true
  }
  if (event.ctrlKey || event.metaKey || event.altKey) return false
  if (event.code === 'Digit2' && shiftKey) {
    show()
    return true
  }
  const onCanvas = event.target instanceof HTMLElement && event.target.closest('.design-stage') !== null
  const [first] = chosen(openDesign)
  if (key === 'Escape') {
    if (view.get().tool !== 'select') view.set({ tool: 'select' })
    else if (first) choose(view, design, design.layers.has(first.parent) ? [first.parent] : [])
    else return false
    return true
  }
  if (!shiftKey) {
    const tool = (Object.entries(TOOL_KEYS) as [Tool, string][]).find(([, letter]) => letter.toLowerCase() === key.toLowerCase())?.[0]
    if (tool && (!readOnly || tool === 'select' || tool === 'hand')) {
      view.set({ tool, editing: null })
      return true
    }
  }
  if (!readOnly && (key === 'Delete' || key === 'Backspace') && first) {
    void deleteChosen(openDesign)
    return true
  }
  if (!onCanvas) return false
  if (key === 'Tab') return first !== undefined && chooseNext(openDesign, shiftKey ? -1 : 1)
  if (key === 'Enter' && first) {
    const inner = first.layers.filter(({ hidden, locked }) => !hidden && !locked).at(-1)
    if (first.kind === 'text' && !readOnly && !first.locked) view.set({ editing: first.id, selected: [first.id], range: [0, Number.MAX_SAFE_INTEGER] })
    else if (inner) choose(view, design, [inner.id])
    else return false
    return true
  }
  const way = ARROWS[key]
  if (!way || readOnly || !first) return false
  const far = shiftKey ? 10 : 1
  return nudge(openDesign, { x: way[0] * far, y: way[1] * far })
}
