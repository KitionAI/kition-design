/** What every part of the editor works with: the open design, its pages as drawn, and what is chosen. */
import { createContext, useContext, useEffect, useMemo, useRef, type ReactNode } from 'react'
import type { HostConnection, KitEngine, Phrases, Strings } from '@kition/base/editor'
import type { Design } from './design/model'
import type { PageViews } from './design/pages'
import type { Drafts } from './make/drafts'
import type { Making } from './make/session'
import type { PictureAssets } from './pictures/assets'
import type { Pictures } from './pictures/pictures'
import type { Answer, Live } from './view/live'
import { useStore, type Store } from './view/store'
import type { View } from './view/view'

export type Step = { command: string; params: Record<string, unknown> }

export type OpenDesign = {
  design: Design
  doc: KitEngine
  /** Another number after every change of the design. */
  change: number
  views: PageViews
  pictures: Pictures
  /** The host's keeping of pictures; `null` until the design is open. */
  assets: PictureAssets | null
  host: HostConnection
  /** Draws designs that are not made yet. */
  drafts: Drafts
  /** What the person asked the model for, and what came of it. */
  making: Store<Making>
  view: Store<View>
  /** Runs a command as one step to undo. Its answer; `null` when it was refused, which the person is told. */
  run: (command: string, params: Record<string, unknown>) => Promise<Answer | null>
  /** Runs several commands as one step to undo: all, or none. What each answered. `at`: only while the design is at this revision. */
  steps: (steps: readonly Step[], at?: number) => Promise<readonly Answer[] | null>
  /** Asks the engine, which changes nothing; `null` when it does not know. */
  query: <R>(command: string, params: Record<string, unknown>) => Promise<R | null>
  /** Begins a value under the hand. */
  live: () => Live
  readOnly: boolean
  /** Whether the design may have more pages: an SVG has one. */
  morePages: boolean
  t: Strings
  /** The language new words and names are in. */
  language: 'en' | 'zh'
  /** The engine's own names in the person's language. */
  phrase: Phrases
}

const DesignContext = createContext<OpenDesign | null>(null)

export function DesignProvider({ value, children }: { value: OpenDesign | null; children: ReactNode }) {
  return <DesignContext.Provider value={value}>{children}</DesignContext.Provider>
}

export function useDesign(): OpenDesign {
  const openDesign = useContext(DesignContext)
  if (!openDesign) throw new Error('useDesign outside the editor')
  return openDesign
}

/** A part of what is shown; the component is drawn again when that part changes. */
export function useView<R>(pick: (view: View) => R): R {
  return useStore(useDesign().view, pick)
}

/** Several commands as one: the command itself when there is one. */
export const together = (steps: readonly Step[]): Step => (steps.length === 1 && steps[0] ? steps[0] : { command: 'edit.steps', params: { steps } })

export type Hand = {
  /** A value a control gives: `final` once it is let go of. */
  change: (steps: readonly Step[], final: boolean) => void
  cancel: () => void
}

/** For a control that gives values while it is dragged: one step to undo for all of them. */
export function useHand(): Hand {
  const openDesign = useDesign()
  const latest = useRef(openDesign)
  latest.current = openDesign
  const held = useRef<Live | null>(null)
  // A control that goes away under the hand leaves the value it gave last.
  useEffect(() => () => void (held.current = null), [])
  return useMemo(
    () => ({
      change: (steps, final) => {
        if (!steps.length) return
        const { command, params } = together(steps)
        if (final && !held.current) void latest.current.run(command, params)
        else (held.current ??= latest.current.live()).put(command, params)
        if (final) held.current = null
      },
      cancel: () => {
        void held.current?.cancel()
        held.current = null
      },
    }),
    [],
  )
}
