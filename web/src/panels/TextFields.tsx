/** How the letters of a text look: of the characters that are chosen while it is written in, else of all. */
import { useEffect, useMemo, useState } from 'react'
import { PanelSection, Segmented } from '@kition/sdk/editor'
import { ComboInput } from '@kition/tessera/ui'
import { TextAlignCenterIcon, TextAlignEndIcon, TextAlignJustifyIcon, TextAlignStartIcon } from '@kition/tessera/icons/react'
import type { Detail } from '../design/details'
import { common, painted, without, type Look } from '../design/ranges'
import { useHand, useView, useVisual, type Step } from '../visual'
import { Choose, NumberOf, Row, alike, differ } from './fields'
import { PaintField, type Picked } from './PaintField'

type Font = { fontFamily: string; weights?: { from: number; to: number }[]; names?: string[] }

/** The design's fonts, asked for once. */
function useFonts(): readonly Font[] {
  const { query } = useVisual()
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

export function TextFields({ details }: { details: readonly Detail[] }) {
  const { design, run, t } = useVisual()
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
      const left = ranges.length ? { ranges: without(ranges, [...keys, ...(keys.includes('color') || keys.includes('colorSwatch') ? ['color', 'colorSwatch'] : [])]) } : {}
      return { command: 'text.set', params: { id: detail.id, ...look, ...('ranges' in left ? { ranges: left.ranges.length ? left.ranges : null } : {}) } }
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
  const styleOf = ({ textStyle }: Detail) => textStyle ?? ''

  return (
    <PanelSection id="panel:text" title={t('panel.text')} testId="visual-text">
      {design.textStyles.length ? (
        <Choose
          label={t('text.style')}
          value={alike(details, styleOf) ?? null}
          mixed={differ(details, styleOf)}
          choices={[['', t('text.ownStyle')], ...design.textStyles.map(({ id, name }) => [id, name] as const)]}
          onChange={(textStyle) =>
            hand.change(
              // The style's own look comes to be seen: the text says nothing of it itself.
              details.map(({ id }) => ({ command: 'text.set', params: textStyle ? { id, textStyle, fontFamily: null, fontWeight: null, fontSize: null, color: null, letterSpacing: null, lineSpacing: null } : { id, textStyle: null } })),
              true,
            )
          }
          testId="visual-text-style"
        />
      ) : null}
      <Row label={t('text.font')}>
        <ComboInput
          label={t('text.font')}
          value={family ?? ''}
          placeholder={t('mixed')}
          options={fonts.map(({ fontFamily, names }) => ({ value: fontFamily, label: names?.length ? `${fontFamily} · ${names[0]}` : fontFamily, keywords: names?.join(' ') ?? '' }))}
          onCommit={(fontFamily) => fontFamily && fontFamily !== family && give({ fontFamily }, true)}
          filter
          size="sm"
          width="100%"
          testId="visual-font"
        />
      </Row>
      <Choose label={t('text.weight')} value={weight === undefined ? null : String(weight)} mixed={weight === undefined} choices={weights} onChange={(value) => give({ fontWeight: Number(value) }, true)} testId="visual-weight" />
      <div className="visual-pair">
        <NumberOf label={t('text.size')} details={details} of={seen('fontSize')} min={1} max={5000} onSet={(fontSize, final) => give({ fontSize }, final)} testId="visual-font-size" />
        <NumberOf
          label={t('text.lineSpacing')}
          details={details}
          of={({ drawn }) => drawn.lineSpacing}
          min={0.5}
          max={5}
          step={0.05}
          onSet={(lineSpacing, final) => hand.change(details.map(({ id }) => ({ command: 'text.set', params: { id, lineSpacing } })), final)}
          testId="visual-line-spacing"
        />
      </div>
      <NumberOf label={t('text.letterSpacing')} details={details} of={(detail) => Math.round((seen('letterSpacing')(detail) ?? 0) * 1000) / 10} min={-50} max={200} unit="%" onSet={(value, final) => give({ letterSpacing: value / 100 }, final)} testId="visual-letter-spacing" />
      <PaintField label={t('text.color')} paint={color ? { color } : null} {...(swatch ? { swatch } : {})} mixed={differ(details, seen('color'))} onPick={pick} testId="visual-text-color" />
      <Row label={t('text.align')}>
        <Segmented
          label={t('text.align')}
          value={alike(details, ({ drawn }) => drawn.align ?? 'left') ?? null}
          segments={[
            { value: 'left', icon: TextAlignStartIcon, label: t('text.left') },
            { value: 'center', icon: TextAlignCenterIcon, label: t('text.center') },
            { value: 'right', icon: TextAlignEndIcon, label: t('text.right') },
            { value: 'justify', icon: TextAlignJustifyIcon, label: t('text.justify') },
          ]}
          onChange={(align) => hand.change(details.map(({ id }) => ({ command: 'text.set', params: { id, align } })), true)}
          testId="visual-align"
        />
      </Row>
      <Choose
        label={t('text.verticalAlign')}
        value={alike(details, ({ drawn }) => drawn.verticalAlign ?? 'top') ?? null}
        choices={[['top', t('text.top')], ['center', t('text.middle')], ['bottom', t('text.bottom')]]}
        onChange={(verticalAlign) => hand.change(details.map(({ id }) => ({ command: 'text.set', params: { id, verticalAlign } })), true)}
        testId="visual-vertical-align"
      />
      {one && details.length === 1 && one.drawn.fontFamily ? (
        <button
          type="button"
          className="visual-link"
          data-testid="visual-save-style"
          onClick={() => {
            const { fontFamily, fontWeight, fontSize, letterSpacing, lineSpacing, color: ink } = one.drawn
            const looks = Object.entries({ fontFamily, fontWeight, fontSize, letterSpacing, lineSpacing }).filter(([, value]) => value !== undefined)
            const name = t('brand.newStyle', { count: design.textStyles.length + 1 })
            void run('edit.steps', {
              steps: [
                { command: 'style.add', params: { name, ...Object.fromEntries(looks), ...(one.colorSwatch ? { colorSwatch: one.colorSwatch } : ink ? { color: ink } : {}) } },
                { command: 'text.set', params: { id: one.id, textStyle: '$0', fontFamily: null, fontWeight: null, fontSize: null, color: null, letterSpacing: null, lineSpacing: null } },
              ],
            })
          }}
        >
          {t('text.saveStyle')}
        </button>
      ) : null}
    </PanelSection>
  )
}
