/**
 * The pages as the engine draws them: each layer as SVG with a print of it, so that a change brings only
 * the layers that look different, and where every layer lies.
 */
import { useSyncExternalStore } from 'react'
import type { KitEngine } from '@kition/base/editor'
import type { Size } from './model'
import type { Place } from '../canvas/geometry'

export type Art = { print: string; svg: string }
export type PageView = {
  size: Size
  /** What is behind the layers, as SVG. */
  background: string
  /** The page's own layers, from back to front. */
  order: readonly string[]
  layers: ReadonlyMap<string, Art>
  /** Where each layer lies on the page, those in frames and groups too. */
  frames: Readonly<Record<string, Place>>
  /** The rows and columns of which nothing is seen but the layers in them. */
  plain: ReadonlySet<string>
}

type Told = { size: Size; background: string; order: string[]; layers: Record<string, Art>; frames: Record<string, Place>; plain: string[] }

export class PageViews {
  private readonly held = new Map<string, { view: PageView | null; revision: number }>()
  private wanted: { pages: readonly string[]; revision: number } = { pages: [], revision: -1 }
  private running = false
  private readonly listeners = new Set<() => void>()

  constructor(private readonly doc: KitEngine) {}

  /** Has these pages drawn as they are at `revision`, the first of them first. */
  want(pages: readonly string[], revision: number): void {
    this.wanted = { pages, revision }
    void this.run()
  }

  /** The design has not changed and looks different: a picture has come. */
  again(): void {
    for (const held of this.held.values()) held.revision = -1
    void this.run()
  }

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  get(page: string): PageView | null {
    return this.held.get(page)?.view ?? null
  }

  private async run(): Promise<void> {
    if (this.running) return
    this.running = true
    try {
      for (;;) {
        const { pages, revision } = this.wanted
        // After each page from the first again: the one that is worked on is never behind the others.
        const page = pages.find((id) => (this.held.get(id)?.revision ?? -2) < revision)
        if (page === undefined) return
        const before = this.get(page)
        const view = await this.ask(page, before)
        this.held.set(page, { view: view ?? before, revision })
        for (const listener of [...this.listeners]) listener()
      }
    } finally {
      this.running = false
    }
  }

  private async ask(page: string, before: PageView | null): Promise<PageView | null> {
    const known = Object.fromEntries([...(before?.layers ?? [])].map(([id, { print }]) => [id, print]))
    try {
      const told = JSON.parse(await this.doc.invoke<string>('pageView', page, JSON.stringify(known))) as Told
      const layers = new Map<string, Art>()
      for (const id of told.order) {
        const art = told.layers[id] ?? before?.layers.get(id)
        if (art) layers.set(id, art)
      }
      return { size: told.size, background: told.background, order: told.order, layers, frames: told.frames, plain: new Set(told.plain) }
    } catch {
      // The page is gone by now, or the document is closed.
      return null
    }
  }
}

/** A page as it is drawn now; it is another object once it is drawn anew. */
export function usePageView(views: PageViews, page: string): PageView | null {
  return useSyncExternalStore(views.subscribe, () => views.get(page))
}
