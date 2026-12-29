/** What an arrangement draws on: it collects the commands that make one page, and knows the page's measures. */
import type { Step } from '../openDesign'
import type { Size } from '../design/model'
import { contrast } from './color'
import { linesAt, setIn, widthOf, type Room } from './letters'
import { outline } from './outline'
import { displayFor, textFor, type Face, type Look, type Paint } from './looks'
import { ROLE_NAMES, type Role, type Words } from './words'

export type Rect = { x: number; y: number; width: number; height: number }
export type Picture = Readonly<Record<string, unknown>>
type More = Record<string, unknown>
type Pad = { left: number; top: number; right: number; bottom: number }
type Flow = { gap?: number; pad?: Partial<Pad> | number; align?: 'start' | 'center' | 'end' | 'baseline'; distribute?: 'start' | 'center' | 'end' | 'spaceBetween' }

export type Given = {
  page: string
  size: Size
  look: Look
  words: Words
  /** The brand color of each paint, by its id in the design or the step that makes it. */
  swatches: Readonly<Record<Paint, string>>
  language: 'en' | 'zh'
  /** The file of a picture, as `image.add` takes it. */
  picture?: Picture | undefined
  /** How many steps come before these. */
  after: number
}

const round = (value: number): number => Math.round(value * 10) / 10
/** A box, or only its sides for what a row or a column places. */
type Sides = Pick<Rect, 'width' | 'height'> & Partial<Rect>
const boxed = (rect: Sides): Record<string, number> => Object.fromEntries(Object.entries(rect).map(([side, value]) => [side, round(value)]))
const corners = (radius: number) => ({ topLeft: radius, topRight: radius, bottomRight: radius, bottomLeft: radius })

export class Board {
  readonly steps: Step[] = []
  readonly width: number
  readonly height: number
  /** The shorter side: what sizes are taken from. */
  readonly side: number
  /** The room kept free at the edges. */
  readonly margin: number
  /** Letters that are read on a phone. */
  body: number
  readonly wide: boolean
  readonly tall: boolean
  private details = 0

  constructor(readonly given: Given) {
    const { width, height } = given.size
    this.width = width
    this.height = height
    this.side = Math.min(width, height)
    this.wide = width / height > 1.25
    this.tall = height / width > 1.2
    this.margin = Math.round(this.side * (this.wide ? 0.09 : 0.075))
    // A flat page is seen as wide as a high one, so its letters are large against its height.
    this.body = Math.round(Math.max(this.side * 0.038, Math.min(width, 1600) * 0.034))
    if (this.wide) this.settle(this.inside.height, width * 0.5)
  }

  /** Makes the small letters smaller until all the words go below each other in a height, with a title over them. */
  settle(height: number, width: number): void {
    const { kicker, subtitle, details = [], action } = this.words
    const least = this.side * 0.03
    for (; this.body > least; this.body -= 1) {
      const { body } = this
      const lines = (text: string, size: number) => Math.min(2, linesAt(text, size, width, this.plain(text).fontFamily)) * size * 1.45
      const high = (kicker ? body * 1.9 : 0) + body * 3.4 + (subtitle ? lines(subtitle, body * 1.22) + body * 0.6 : 0)
        + details.slice(0, 2).reduce((sum, one) => sum + lines(one, body) + body * 0.3, 0) + (action ? body * 2.6 : 0) + body * 1.4
      if (high <= height) return
    }
  }

  get words(): Words {
    return this.given.words
  }

  /** The room inside the margins. */
  get inside(): Rect {
    return { x: this.margin, y: this.margin, width: this.width - 2 * this.margin, height: this.height - 2 * this.margin }
  }

  /** `paper` or `ink`, the one that is read on `ground`. */
  on(ground: Paint): Paint {
    const { colors } = this.given.look
    return contrast(colors.paper, colors[ground]) >= contrast(colors.ink, colors[ground]) ? 'paper' : 'ink'
  }

  /** The first of `paints` that is read on `ground`, else that which `on` finds. */
  first(ground: Paint, ...paints: Paint[]): Paint {
    const { colors } = this.given.look
    return paints.find((paint) => contrast(colors[paint], colors[ground]) >= 4.5) ?? this.on(ground)
  }

  add(command: string, params: More): string {
    this.steps.push({ command, params })
    return `$${this.given.after + this.steps.length - 1}`
  }

  swatch(paint: Paint): string {
    return this.given.swatches[paint]
  }

  private called(en: string, zh: string): string {
    return this.given.language === 'zh' ? zh : en
  }

  ground(paint: Paint): void {
    this.add('page.set', { id: this.given.page, fillSwatch: this.swatch(paint) })
  }

  shape(rect: Sides, paint: Paint | null, more: More & { preset?: string; d?: string; view?: readonly [number, number]; radius?: number; in?: string } = {}): string {
    const { preset, d, view: [across, down] = [100, 100], radius, in: parent = this.given.page, ...rest } = more
    return this.add('shape.add', {
      parent,
      name: this.called('Shape', '形状'),
      frame: boxed(rect),
      ...(paint ? { fillSwatch: this.swatch(paint) } : { fill: { none: true } }),
      ...(d ? { geometry: { paths: [{ width: across, height: down, d: outline(d), filled: true }] } } : preset ? { geometry: { preset } } : {}),
      ...(radius ? { corners: corners(round(radius)) } : {}),
      ...rest,
    })
  }

  circle(x: number, y: number, radius: number, paint: Paint | null, more: More & { in?: string } = {}): string {
    return this.shape({ x: x - radius, y: y - radius, width: 2 * radius, height: 2 * radius }, paint, { preset: 'ellipse', ...more })
  }

  picture(rect: Rect, more: More & { radius?: number } = {}): string | null {
    const { radius, ...rest } = more
    if (!this.given.picture) return null
    return this.add('image.add', { parent: this.given.page, ...this.given.picture, frame: boxed(rect), ...(radius ? { corners: corners(round(radius)) } : {}), ...rest })
  }

  private flow(direction: 'vertical' | 'horizontal', rect: Partial<Rect>, { gap = 0, pad = 0, align, distribute }: Flow, more: More & { in?: string; paint?: Paint; radius?: number }): string {
    const { in: parent = this.given.page, paint, radius, ...rest } = more
    const all = typeof pad === 'number' ? { left: pad, top: pad, right: pad, bottom: pad } : { left: 0, top: 0, right: 0, bottom: 0, ...pad }
    const padding = Object.fromEntries(Object.entries(all).map(([side, value]) => [side, round(value)]))
    const frame = Object.fromEntries(Object.entries(rect).map(([side, value]) => [side, round(value)]))
    return this.add('frame.add', {
      parent,
      name: paint ? this.called('Panel', '底板') : this.called('Words', '文字'),
      ...(Object.keys(frame).length ? { frame } : {}),
      ...(paint ? { fillSwatch: this.swatch(paint) } : {}),
      ...(radius ? { corners: corners(round(radius)) } : {}),
      layout: { direction, gap: round(gap), padding, ...(align ? { align } : {}), ...(distribute ? { distribute } : {}) },
      ...rest,
    })
  }

  /** Layers below each other; without a height it is as high as they are. */
  column(rect: Partial<Rect>, flow: Flow = {}, more: More & { in?: string; paint?: Paint; radius?: number } = {}): string {
    return this.flow('vertical', rect, flow, more)
  }

  row(rect: Partial<Rect>, flow: Flow = {}, more: More & { in?: string; paint?: Paint; radius?: number } = {}): string {
    return this.flow('horizontal', rect, flow, more)
  }

  /** Words at a size, as wide as they are, or as wide as what holds them with `fill`. */
  write(role: Role, text: string, face: Face, size: number, paint: Paint, { fill = false, name, ...more }: More & { in?: string; fill?: boolean; name?: string } = {}): string {
    const { in: parent = this.given.page, ...rest } = more
    const called = ROLE_NAMES[this.given.language][role]
    if (role === 'detail') this.details += 1
    return this.add('text.add', {
      parent,
      name: name ?? (role === 'detail' && this.details > 1 ? `${called} ${this.details}` : called),
      text,
      ...face,
      fontSize: Math.max(8, Math.round(size)),
      colorSwatch: this.swatch(paint),
      ...(fill ? { sizing: { horizontal: 'fill' } } : {}),
      ...rest,
    })
  }

  display(text: string): Face {
    return displayFor(this.given.look, text)
  }

  plain(text: string, weight?: number): Face {
    const face = textFor(this.given.look, text)
    return weight ? { ...face, fontWeight: weight } : face
  }

  /** The title as large as a room lets it be, with its breaks. */
  title(room: { width: number; height: number; lines?: number; most?: number }, text = this.words.title): { text: string; size: number; face: Face; spacing: number } {
    const face = this.display(text)
    const spacing = 1.12
    const asked: Room = { ...room, font: face.fontFamily, spacing }
    return { ...setIn(text, asked), face, spacing }
  }

  /** Words of the text face, no larger than `size`, and a little smaller when that spares them a line. */
  fits(text: string, size: number, width: number, lines: number): number {
    const { fontFamily } = this.plain(text)
    for (let most = 1; most <= lines; most += 1) {
      const least = most < lines ? 0.84 : 0.6
      for (let now = size; now >= size * least; now *= 0.97) if (linesAt(text, now, width * 0.97, fontFamily) <= most) return Math.round(now)
    }
    return Math.round(size * 0.6)
  }

  /** How wide words come out, about. */
  wideness(text: string, size: number, face: Face): number {
    return widthOf(text, face.fontFamily) * size
  }
}
