/**
 * Designs drawn before they are made: a second document of the engine, which no one sees and no file has,
 * draws each plan, and what is kept is its picture. The open design is not touched.
 */
import { KitEngine, base64 } from '@kition/base/editor'
import type { Size } from '../design/model'
import { engineManifest } from '../engine'
import { typeOf } from '../pictures/pictures'
import { KIND_SIZES } from './kinds'
import { PAINT_NAMES, PAINTS } from './looks'
import { composing, type Plan } from './plan'

type Told = { size: Size; background: string; order: string[]; layers: Record<string, { print: string; svg: string }> }
type Wanted = { key: string; plan: Plan; language: 'en' | 'zh' }

const PAGE = 'page:page'
const NAMED = /kition-asset:[0-9a-zA-Z:_-]+/g
/** The most pictures that are kept. */
const MOST = 400
/** When a font that could not be had is asked for again, in milliseconds: soon at first, then less and less often. */
const [SOON, LATE] = [1200, 30_000]
/** Fonts that come one after another are waited for this long, to draw once for all of them. */
const TOGETHER = 150

export const sizeOfPlan = ({ size, kind }: Plan): Size => size ?? KIND_SIZES[kind]

/** What makes two plans look the same. */
export function keyOf(plan: Plan, language: 'en' | 'zh'): string {
  const { width, height } = sizeOfPlan(plan)
  const { data, asset } = (plan.picture ?? {}) as { data?: string; asset?: unknown }
  return JSON.stringify([plan.arrangement, plan.keeps ?? plan.look.colors, plan.look.faces.display, plan.words, plan.mark, width, height, language, asset ?? (data ? [data.length, data.slice(-64)] : null)])
}

export class Drafts {
  private engine: Promise<KitEngine> | null = null
  /** The pictures by what they are of; `null` for a plan that could not be drawn. */
  private readonly drawn = new Map<string, string | null>()
  /** Those drawn without one of their fonts. */
  private readonly unsure = new Map<string, Wanted>()
  private readonly watchers = new Map<string, Set<() => void>>()
  private waiting: Wanted[] = []
  private running = false
  private timer = 0
  private wait = SOON
  private gone = false
  private readonly lent = new Set<string>()

  /** `bytesOf` gives the file of a picture of the open design. */
  constructor(private readonly bytesOf: (ref: string) => Promise<Uint8Array | null>) {}

  get(key: string): string | null | undefined {
    return this.drawn.get(key)
  }

  /** Has a plan drawn; `told` is called whenever there is a picture of it. Answers how to stop hearing of it. */
  want(key: string, plan: Plan, language: 'en' | 'zh', told: () => void): () => void {
    const watchers = this.watchers.get(key) ?? new Set()
    this.watchers.set(key, watchers.add(told))
    if (!this.drawn.has(key)) this.ask({ key, plan, language })
    return () => {
      watchers.delete(told)
      if (watchers.size || this.watchers.get(key) !== watchers) return
      this.watchers.delete(key)
      this.waiting = this.waiting.filter((one) => one.key !== key)
    }
  }

  private ask(wanted: Wanted): void {
    if (!this.waiting.some(({ key }) => key === wanted.key)) this.waiting.push(wanted)
    void this.run()
  }

  /** What was drawn without its fonts is drawn anew once some have come, or after a while; what no one sees is forgotten. */
  private later(came = false): void {
    window.clearTimeout(this.timer)
    if (!this.unsure.size) this.wait = SOON
    if (!this.unsure.size || this.gone) return
    this.timer = window.setTimeout(() => {
      if (!came) this.wait = Math.min(2 * this.wait, LATE)
      const all = [...this.unsure.values()]
      this.unsure.clear()
      for (const one of all) {
        if (this.watchers.has(one.key)) this.ask(one)
        else this.forget(one.key)
      }
    }, came ? TOGETHER : this.wait)
  }

  private forget(key: string): void {
    const url = this.drawn.get(key)
    this.drawn.delete(key)
    this.unsure.delete(key)
    if (url) URL.revokeObjectURL(url)
  }

  dispose(): void {
    this.gone = true
    window.clearTimeout(this.timer)
    this.waiting = []
    void this.engine?.then((engine) => engine.dispose(), () => undefined)
    for (const url of this.drawn.values()) if (url) URL.revokeObjectURL(url)
    this.drawn.clear()
  }

  private async run(): Promise<void> {
    if (this.running) return
    this.running = true
    try {
      for (;;) {
        const next = this.waiting[0]
        if (!next || this.gone) return
        const { url, lacks } = await this.draw(next.plan, next.language).catch(() => ({ url: null, lacks: false }))
        if (this.gone) return void (url && URL.revokeObjectURL(url))
        this.waiting = this.waiting.filter((one) => one !== next)
        this.forget(next.key)
        this.drawn.set(next.key, url)
        if (lacks) this.unsure.set(next.key, next)
        for (const old of this.drawn.keys()) {
          if (this.drawn.size <= MOST) break
          if (!this.watchers.has(old)) this.forget(old)
        }
        for (const told of this.watchers.get(next.key) ?? []) told()
      }
    } finally {
      this.running = false
      this.later()
    }
  }

  private async create(): Promise<KitEngine> {
    const engine = await KitEngine.create(engineManifest(), 'Draft.kdesign', 1080, 1440)
    engine.onResources(() => this.later(true))
    return engine
  }

  private async open(): Promise<KitEngine> {
    this.engine ??= this.create()
    const engine = await this.engine
    if (!engine.stopped) return engine
    // An engine that stopped answers nothing more: another one draws the rest.
    this.lent.clear()
    this.engine = this.create()
    return this.engine
  }

  private async draw(plan: Plan, language: 'en' | 'zh'): Promise<{ url: string; lacks: boolean }> {
    const engine = await this.open()
    const size = sizeOfPlan(plan)
    const asset = (plan.picture?.asset as { asset?: unknown } | undefined)?.asset
    if (typeof asset === 'string' && !this.lent.has(asset)) {
      const bytes = await this.bytesOf(asset)
      if (bytes?.byteLength) await engine.invoke('giveAsset', asset, new Uint8Array(bytes))
      this.lent.add(asset)
    }
    // The colors of the open design are there before the plan, which leaves them as they are.
    const { keeps } = plan
    const brand = keeps ? PAINTS.map((paint) => ({ command: 'swatch.add', params: { name: PAINT_NAMES[language][paint], color: { rgb: keeps[paint] } } })) : []
    const steps = [{ command: 'page.set', params: { id: PAGE, ...size } }, ...brand, composing(plan, PAGE, language)]
    await engine.execute('edit.steps', { steps })
    try {
      const look = async (known: Told['layers'] = {}) => {
        const prints = Object.fromEntries(Object.entries(known).map(([id, { print }]) => [id, print]))
        const told = JSON.parse(await engine.invoke<string>('pageView', PAGE, JSON.stringify(prints))) as Told
        return { ...told, layers: { ...known, ...told.layers } }
      }
      // The first look has the fonts read that the words need. With those that are there now it is drawn once more.
      const first = await look()
      const lacks = (JSON.parse(await engine.invoke<string>('packageResources')) as unknown[]).length > 0
      const { background, order, layers } = await look(first.layers)
      const drawn = await this.withPictures(engine, background + order.map((id) => layers[id]?.svg ?? '').join(''))
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 ${size.width} ${size.height}" width="${size.width}" height="${size.height}">${drawn}</svg>`
      return { url: URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' })), lacks }
    } finally {
      await engine.execute('edit.undo')
    }
  }

  /** A picture in a picture must hold its file itself. */
  private async withPictures(engine: KitEngine, svg: string): Promise<string> {
    let whole = svg
    for (const ref of new Set(svg.match(NAMED))) {
      const bytes = await engine.invoke<Uint8Array>('assetBytes', ref).catch(() => null)
      if (bytes?.byteLength) whole = whole.replaceAll(ref, `data:${typeOf(bytes) ?? 'image/png'};base64,${base64(bytes)}`)
    }
    return whole
  }
}
