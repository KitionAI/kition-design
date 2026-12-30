/** All that the chosen layers say of themselves (`layer.get`), asked again after every change. */
import { useEffect, useRef, useState } from 'react'
import { useDesign, type Step } from '../openDesign'
import type { Box, Color, LayerKind, Paint } from './model'
import type { Look, Range } from './ranges'

export type Stroke = { color?: Color; width?: number; dash?: string; penAlign?: string }
export type Shadow = { color?: Color; blur: number; distance: number; angle: number }
export type Corners = { topLeft: number; topRight: number; bottomRight: number; bottomLeft: number }
export type Layout = {
  direction: 'horizontal' | 'vertical'
  gap?: number
  padding?: { left?: number; top?: number; right?: number; bottom?: number }
  align?: string
  distribute?: string
}

export type Detail = {
  id: string
  kind: LayerKind
  name: string
  page: string
  parent: string
  frame: Box
  rotation?: number
  opacity?: number
  blendMode?: string
  hidden?: boolean
  locked?: boolean
  text?: string
  textStyle?: string
  fillSwatch?: string
  strokeSwatch?: string
  colorSwatch?: string
  ranges?: Range[]
  sizing?: { horizontal: string; vertical: string }
  corners?: Corners
  clip?: boolean
  layout?: Layout
  geometry?: { preset?: string }
  crop?: { left?: number; top?: number; right?: number; bottom?: number }
  focus?: { x: number; y: number }
  source?: string
  inherited?: string[]
  /** What it is drawn with: brand, text style and source filled in. */
  drawn: Look & { text?: string; align?: string; verticalAlign?: string; lineSpacing?: number; lines?: number; fill?: Paint; stroke?: Stroke; effects?: { shadow?: Shadow } & Record<string, unknown> }
}

/** What a layer on a page of another size takes from the one it follows; how large it is drawn is in `drawn`. */
const FOLLOWED = ['opacity', 'blendMode', 'hidden', 'text', 'textStyle', 'fillSwatch', 'strokeSwatch', 'colorSwatch', 'ranges', 'clip', 'geometry', 'crop', 'focus'] as const

type Asks = <R>(command: string, params: Record<string, unknown>) => Promise<R | null>

/** All one layer says of itself, with what it takes from the layer it follows. */
export async function detailOf(query: Asks, id: string): Promise<Detail | null> {
  const detail = await query<Detail>('layer.get', { id })
  const taken = FOLLOWED.filter((name) => detail?.inherited?.includes(name))
  if (!detail?.source || !taken.length) return detail
  const followed = await detailOf(query, detail.source)
  return followed ? { ...Object.fromEntries(taken.map((name) => [name, followed[name]])), ...detail } : detail
}

/** The most layers whose details are asked for at once: for each the engine lays out all of its page. */
export const MOST = 60

/**
 * The details of layers, in the order of `ids`; `null` until they are known, and for more than `MOST`: what is changed
 * is changed on each of them or on none. While they are asked for anew, the last ones.
 */
export function useDetails(ids: readonly string[]): readonly Detail[] | null {
  const { query, change } = useDesign()
  const [known, setKnown] = useState<{ key: string; details: Detail[] } | null>(null)
  const key = ids.length > MOST ? '' : ids.join(' ')
  // While the design changes under the hand, the next questions wait for the answers to the last ones.
  const asking = useRef<{ key: string; again: boolean } | null>(null)
  useEffect(() => {
    if (!key) asking.current = null
    else if (asking.current?.key === key) asking.current.again = true
    else {
      const mine = { key, again: true }
      asking.current = mine
      const ask = async () => {
        while (mine.again && asking.current === mine) {
          mine.again = false
          const all = await Promise.all(key.split(' ').map((id) => detailOf(query, id)))
          if (asking.current === mine) setKnown({ key, details: all.filter((one) => one !== null) })
        }
        if (asking.current === mine) asking.current = null
      }
      void ask()
    }
  }, [change, key, query])
  useEffect(() => () => void (asking.current = null), [])
  return known?.key === key && key ? known.details : null
}

/** What gives each of them a look: one command for all that take the same. */
export function giving(details: readonly Detail[], look: (detail: Detail) => Record<string, unknown>): Step[] {
  const all = new Map<string, { ids: string[]; its: Record<string, unknown> }>()
  for (const detail of details) {
    const its = look(detail)
    const key = JSON.stringify(its)
    const there = all.get(key)
    if (there) there.ids.push(detail.id)
    else all.set(key, { ids: [detail.id], its })
  }
  return [...all.values()].map(({ ids, its }) => ({ command: 'layer.set', params: { ids, ...its } }))
}
