/** All that the chosen layers say of themselves (`layer.get`), asked again after every change. */
import { useEffect, useState } from 'react'
import { useDesign } from '../openDesign'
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

/** More than this many are not asked for one by one. */
const MOST = 60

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

/** The details of layers, in the order of `ids`; `null` until they are known. While they are asked for anew, the last ones. */
export function useDetails(ids: readonly string[]): readonly Detail[] | null {
  const { query, change } = useDesign()
  const [known, setKnown] = useState<{ key: string; details: Detail[] } | null>(null)
  const key = ids.slice(0, MOST).join(' ')
  useEffect(() => {
    if (!key) return
    let stale = false
    void Promise.all(key.split(' ').map((id) => detailOf(query, id))).then((all) => {
      if (!stale) setKnown({ key, details: all.filter((one) => one !== null) })
    })
    return () => {
      stale = true
    }
  }, [change, key, query])
  return known?.key === key && key ? known.details : null
}
