/** The design as the editor reads it: the engine's `file.inspect`, with every layer to be found by its id. */

export type Box = { x: number; y: number; width: number; height: number }
export type Size = { width: number; height: number }
export type Color = { rgb: string; alpha?: number }
export type LayerKind = 'frame' | 'group' | 'shape' | 'text' | 'image' | 'code'

export type Layer = {
  id: string
  kind: LayerKind
  name: string
  /** Its box in what it lies in. */
  frame: Box
  /** The first of its words. */
  text?: string
  /** A frame that lays out its layers says which way. */
  direction?: 'horizontal' | 'vertical'
  hidden: boolean
  locked: boolean
  /** The layer of another size it follows. */
  source?: string
  /** From back to front. */
  layers: readonly Layer[]
  /** What it lies in: a layer, or the page. */
  parent: string
  page: string
}

export type Page = {
  id: string
  name: string
  size: Size
  fill?: Paint
  fillSwatch?: string
  /** The page it is another size of. */
  source?: string
  layers: readonly Layer[]
}

export type GradientStop = { position: number; color: Color }
/** What fills something (`office.Fill`), as far as the editor offers it. */
export type Paint = { color?: Color; gradient?: { angle?: number; stops: GradientStop[] }; none?: true }

export type Swatch = { id: string; name: string; color: Color }
export type TextStyle = {
  id: string
  name: string
  fontFamily?: string
  fontWeight?: number
  fontSize?: number
  color?: Color
  colorSwatch?: string
  letterSpacing?: number
  lineSpacing?: number
}

export type Design = {
  /** The engine's number for the design as it is here: another after every change. */
  revision: number
  name: string
  pages: readonly Page[]
  swatches: readonly Swatch[]
  textStyles: readonly TextStyle[]
  layers: ReadonlyMap<string, Layer>
}

type Told = Record<string, unknown>
const list = (value: unknown): Told[] => (Array.isArray(value) ? (value as Told[]) : [])

function layerOf(told: Told, parent: string, page: string, all: Map<string, Layer>): Layer {
  const id = String(told.id)
  const layer = {
    ...(told as object),
    id,
    hidden: told.hidden === true,
    locked: told.locked === true,
    layers: list(told.layers).map((inner) => layerOf(inner, id, page, all)),
    parent,
    page,
  } as unknown as Layer
  all.set(id, layer)
  return layer
}

export function designOf(told: Readonly<Record<string, unknown>>): Omit<Design, 'revision'> {
  const layers = new Map<string, Layer>()
  const pages = list(told.pages).map((page) => {
    const id = String(page.id)
    return { ...(page as object), id, layers: list(page.layers).map((layer) => layerOf(layer, id, id, layers)) } as unknown as Page
  })
  return { name: String(told.name ?? ''), pages, swatches: list(told.swatches) as unknown as Swatch[], textStyles: list(told.textStyles) as unknown as TextStyle[], layers }
}

export const pageOf = (design: Design, id: string | null): Page | undefined => design.pages.find((page) => page.id === id)

/** Those of `ids` that lie in no other of them, in the order of `ids`. */
export function outermost(design: Design, ids: readonly string[]): Layer[] {
  const chosen = new Set(ids)
  const inside = (layer: Layer): boolean => {
    const holder = design.layers.get(layer.parent)
    return holder !== undefined && (chosen.has(holder.id) || inside(holder))
  }
  return ids.flatMap((id) => design.layers.get(id) ?? []).filter((layer) => !inside(layer))
}

/** The layers beside `layer`, itself among them, from back to front. */
export function besides(design: Design, layer: Layer): readonly Layer[] {
  return design.layers.get(layer.parent)?.layers ?? pageOf(design, layer.page)?.layers ?? []
}

/** The frame that says where `layer` lies, when one does. */
export function laidOutBy(design: Design, layer: Layer): Layer | null {
  const holder = design.layers.get(layer.parent)
  return holder?.direction && !layer.hidden ? holder : null
}

/** What a page or a layer is called in a list. */
export const sizeName = ({ width, height }: Size): string => `${Math.round(width)} × ${Math.round(height)}`
