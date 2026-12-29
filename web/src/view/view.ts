/** What the editor shows and has chosen: its own, and no part of the design. */
import type { Design } from '../design/model'
import type { Store } from './store'

/** The outlines the rail offers, by the names `office.Geometry` has for them. */
export const SHAPES = ['rect', 'ellipse', 'triangle', 'star5', 'heart', 'rightArrow', 'line'] as const
export type Shape = (typeof SHAPES)[number]
export type Tool = 'select' | 'hand' | 'text' | 'frame' | 'code' | `shape.${Shape}`

/** The dialog for sizes: another size of a page, or a new page. */
export type Sizes = { kind: 'adapt'; page: string } | { kind: 'insert' }

/** The panels on the left, one at a time. */
export const SIDES = ['ai', 'ready', 'style', 'words', 'things', 'pictures', 'layers'] as const
export type Side = (typeof SIDES)[number]

export type View = {
  /** The page that is worked on. */
  page: string | null
  selected: readonly string[]
  tool: Tool
  /** The text that is written in. */
  editing: string | null
  /** The characters chosen in it, counted as the engine does. */
  range: readonly [number, number]
  side: Side | null
  /** Whether the panel with every setting of what is chosen is there. */
  more: boolean
  sizes: Sizes | null
}

export const FIRST_VIEW: View = { page: null, selected: [], tool: 'select', editing: null, range: [0, 0], side: null, more: false, sizes: null }

/** Lets go of what the design does not have any more. */
export function follow(view: Store<View>, design: Design): void {
  const now = view.get()
  const selected = now.selected.filter((id) => design.layers.has(id))
  const page = design.pages.some(({ id }) => id === now.page) ? now.page : (design.pages[0]?.id ?? null)
  view.set({
    page,
    ...(selected.length < now.selected.length ? { selected } : {}),
    ...(now.editing && design.layers.get(now.editing)?.kind !== 'text' ? { editing: null } : {}),
    ...(now.sizes?.kind === 'adapt' && !design.pages.some(({ id }) => now.sizes?.kind === 'adapt' && id === now.sizes.page) ? { sizes: null } : {}),
  })
}

/** Chooses layers, and with them the page they are on. */
export function choose(view: Store<View>, design: Design, ids: readonly string[]): void {
  const page = ids.map((id) => design.layers.get(id)?.page).find((id) => id !== undefined)
  view.set({ selected: ids, editing: null, ...(page ? { page } : {}) })
}
