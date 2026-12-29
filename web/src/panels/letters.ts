/** How the letters of texts look: of the characters that are chosen while one is written in, else of all. */
import { useEffect, useMemo, useState } from 'react'
import type { Detail } from '../design/details'
import { common, painted, without, type Look } from '../design/ranges'
import { useDesign, useHand, useView, type Step } from '../openDesign'
import { alike } from './fields'
import type { Picked } from './PaintField'

export type Font = { fontFamily: string; weights?: { from: number; to: number }[]; names?: string[] }

/** The design's fonts, asked for once. */
function useFonts(): readonly Font[] {
  const { query } = useDesign()
  const [fonts, setFonts] = useState<readonly Font[]>([])
  useEffect(() => {
    let gone = false
    void query<{ fonts: Font[] }>('font.list', {}).then((told) => told && !gone && setFonts(told.fonts))
    return () => {
      gone = true
    }
  }, [query])
  return fonts
}

/** The names of weights by their hundreds. */
const WEIGHTS = [100, 200, 300, 400, 500, 600, 700, 800, 900]

export function useLetters(details: readonly Detail[]) {
  const { t } = useDesign()
  const hand = useHand()
  const fonts = useFonts()
  const editing = useView((now) => now.editing)
  const range = useView((now) => now.range)
  const [one] = details
  /** The characters chosen in the text that is written in. */
  const part = one && details.length === 1 && editing === one.id && range[0] < range[1] ? range : null
  const seen = <K extends keyof Look>(key: K) => (detail: Detail): Look[K] | undefined => (part ? common(detail.ranges ?? [], part, key, detail.drawn[key]) : detail.drawn[key])

  const give = (look: Record<string, unknown>, final: boolean) => {
    const keys = Object.keys(look)
    const steps = details.map((detail): Step => {
      const ranges = detail.ranges ?? []
      if (part) return { command: 'text.set', params: { id: detail.id, ranges: painted(ranges, part, look as Look) } }
      // Given to the whole text, no part of it has it otherwise.
      const left = without(ranges, [...keys, ...(keys.includes('color') || keys.includes('colorSwatch') ? ['color', 'colorSwatch'] : [])])
      return { command: 'text.set', params: { id: detail.id, ...look, ...(ranges.length ? { ranges: left.length ? left : null } : {}) } }
    })
    hand.change(steps, final)
  }
  const pick = (picked: Picked, final: boolean) => {
    if ('swatch' in picked) give({ colorSwatch: picked.swatch }, final)
    else if ('paint' in picked && picked.paint.color) give({ color: picked.paint.color }, final)
  }

  const family = alike(details, seen('fontFamily'))
  const weight = alike(details, seen('fontWeight'))
  const weights = useMemo(() => {
    const known = fonts.find(({ fontFamily }) => fontFamily === family)?.weights
    const there = known?.length ? WEIGHTS.filter((value) => known.some(({ from, to }) => value >= from && value <= to)) : WEIGHTS
    return there.map((value) => [String(value), t(`weight.${value}`)] as const)
  }, [family, fonts, t])
  const color = alike(details, seen('color'))
  const swatch = alike(details, (detail) => (part ? common(detail.ranges ?? [], part, 'colorSwatch', detail.colorSwatch) : detail.colorSwatch))
  return { fonts, seen, give, pick, family, weight, weights, color, swatch }
}
