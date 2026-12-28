/** A color, a gradient or nothing: the button that shows it, and what it opens to choose another. */
import { useEffect, useState } from 'react'
import { ColorGrid, ColorPicker, NumberField, Popover, PopoverContent, PopoverTrigger, Segmented, TextInput, parseHex, rgbToHex, type RGB } from '@kition/sdk/editor'
import { GradientStops, SwatchButton, gradientCss } from '@kition/tessera/ui'
import type { Color, GradientStop, Paint } from '../design/model'
import { useVisual } from '../visual'

/** What was chosen: a color of the brand by its id, a paint, or none. */
export type Picked = { swatch: string } | { paint: Paint } | { none: true }

type Kind = 'none' | 'color' | 'gradient'

const kindOf = (paint: Paint | null): Kind => (paint?.gradient ? 'gradient' : paint?.color ? 'color' : 'none')
const rgbOf = (color: Color | undefined): RGB => parseHex(color?.rgb ?? '') ?? [0, 0, 0]
const withRgb = (color: Color | undefined, rgb: RGB): Color => ({ ...color, rgb: rgbToHex(rgb).toUpperCase() })
const stopsFor = (stops: readonly GradientStop[]) => stops.map(({ position, color }, index) => ({ key: String(index), at: position, color: color.rgb, alpha: color.alpha ?? 1 }))
const cssOf = (paint: Paint): string | undefined => (paint.gradient ? gradientCss(stopsFor([...paint.gradient.stops].sort((one, other) => one.position - other.position)), undefined, `${(paint.gradient.angle ?? 0) + 90}deg`) : undefined)

type PaintFieldProps = {
  label: string
  /** What it is now; `null` for nothing. */
  paint: Paint | null
  /** The brand's color it is, by its id. */
  swatch?: string
  mixed?: boolean
  gradient?: boolean
  none?: boolean
  onPick: (picked: Picked, final: boolean) => void
  testId: string
}

export function PaintField({ label, paint, swatch, mixed = false, gradient = false, none = false, onPick, testId }: PaintFieldProps) {
  const { design, t } = useVisual()
  // What the hand chose last, until the design has it.
  const [draft, setDraft] = useState<Paint | null>(null)
  const told = JSON.stringify(paint)
  useEffect(() => setDraft(null), [told])
  const [stop, setStop] = useState('0')
  const now = draft ?? paint
  const kind = kindOf(now)
  const brand = design.swatches.find(({ id }) => id === swatch)
  const give = (next: Paint, final: boolean) => {
    setDraft(next)
    onPick({ paint: next }, final)
  }
  const stops = now?.gradient?.stops ?? []
  const chosen = stops[Number(stop)] ?? stops[0]
  const color = kind === 'gradient' ? chosen?.color : now?.color
  const giveColor = (next: Color, final: boolean) => {
    if (kind !== 'gradient') give({ color: next }, final)
    else give({ gradient: { ...now?.gradient, stops: stops.map((one) => (one === chosen ? { ...one, color: next } : one)) } }, final)
  }
  const turn = (next: Kind) => {
    if (next === kind) return
    if (next === 'none') onPick({ none: true }, true)
    else if (next === 'color') give({ color: stops[0]?.color ?? { rgb: '#000000' } }, true)
    else {
      const from = now?.color ?? { rgb: '#2563EB' }
      give({ gradient: { angle: 90, stops: [{ position: 0, color: from }, { position: 1, color: { rgb: '#FFFFFF' } }] } }, true)
    }
  }
  const kinds = [
    { value: 'color' as const, label: t('paint.color') },
    ...(gradient ? [{ value: 'gradient' as const, label: t('paint.gradient') }] : []),
    ...(none ? [{ value: 'none' as const, label: t('paint.none') }] : []),
  ]
  const hex = color?.rgb.toUpperCase() ?? ''
  const css = now && cssOf(now)
  return (
    <div className="visual-row">
      <span className="visual-label">{label}</span>
      <Popover>
        <PopoverTrigger asChild>
          <SwatchButton
            className="visual-swatch-button"
            color={now?.color?.rgb ?? null}
            alpha={now?.color?.alpha ?? 1}
            {...(css ? { paint: css } : {})}
            mixed={mixed}
            aria-label={label}
            label={mixed ? t('mixed') : (brand?.name ?? (kind === 'color' ? hex : t(`paint.${kind}`)))}
            data-testid={testId}
          />
        </PopoverTrigger>
        <PopoverContent className="visual-paint" align="end" data-testid={`${testId}-menu`}>
          {design.swatches.length ? (
            <ColorGrid
              label={t('brand.colors')}
              colors={design.swatches.map(({ id, name, color: { rgb } }) => ({ color: rgb, value: id, label: name, title: name }))}
              selected={({ value }) => value === swatch}
              onPick={(id) => {
                setDraft(null)
                onPick({ swatch: id }, true)
              }}
              testId={`${testId}-brand`}
            />
          ) : null}
          {kinds.length > 1 ? <Segmented label={label} value={kind} segments={kinds} fill onChange={turn} testId={`${testId}-kind`} /> : null}
          {kind === 'gradient' && now?.gradient ? (
            <>
              <GradientStops
                stops={stopsFor(stops)}
                selected={stop}
                onSelect={setStop}
                onMove={(key, at, final) => give({ gradient: { ...now.gradient, stops: stops.map((one, index) => (String(index) === key ? { ...one, position: at } : one)) } }, final)}
                onAdd={(at) => {
                  setStop(String(stops.length))
                  give({ gradient: { ...now.gradient, stops: [...stops, { position: at, color: chosen?.color ?? { rgb: '#FFFFFF' } }] } }, true)
                }}
                onRemove={(key) => {
                  setStop('0')
                  give({ gradient: { ...now.gradient, stops: stops.filter((_, index) => String(index) !== key) } }, true)
                }}
                minStops={2}
                testId={`${testId}-stops`}
              />
              <NumberField label={t('angle')} value={now.gradient.angle ?? 0} min={-360} max={360} unit="°" onChange={(angle, final) => give({ gradient: { ...now.gradient, angle, stops } }, final)} testId={`${testId}-angle`} />
            </>
          ) : null}
          {kind === 'none' && kinds.length > 1 ? null : (
            <>
              <ColorPicker value={rgbOf(color)} onChange={(rgb, final) => giveColor(withRgb(color, rgb), final)} testId={`${testId}-picker`} />
              <div className="visual-pair">
                <TextInput
                  key={hex}
                  size="sm"
                  aria-label={t('hex')}
                  defaultValue={hex}
                  onCommit={(typed) => {
                    const rgb = parseHex(typed)
                    if (rgb) giveColor(withRgb(color, rgb), true)
                  }}
                  data-testid={`${testId}-hex`}
                />
                <NumberField label={t('opacity')} value={Math.round((color?.alpha ?? 1) * 100)} min={0} max={100} unit="%" onChange={(share, final) => giveColor({ rgb: color?.rgb ?? '#000000', alpha: share / 100 }, final)} testId={`${testId}-alpha`} />
              </div>
            </>
          )}
        </PopoverContent>
      </Popover>
    </div>
  )
}
