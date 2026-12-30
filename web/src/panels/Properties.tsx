/** The panel on the right: what the chosen layers look like, or the page when none is chosen. */
import { Button, IconButton, Panel, PanelSection, TextInput } from '@kition/base/editor'
import {
  AlignCenterHorizontalIcon,
  AlignCenterVerticalIcon,
  AlignEndHorizontalIcon,
  AlignEndVerticalIcon,
  AlignStartHorizontalIcon,
  AlignStartVerticalIcon,
  DistributeSpacingHorizontalIcon,
  DistributeSpacingVerticalIcon,
  ReplaceIcon,
  ScalingIcon,
  type IconComponent,
} from '@kition/tessera/icons/react'
import { MOST, giving, useDetails, type Detail, type Layout, type Shadow, type Stroke } from '../design/details'
import { laidOutBy, pageOf, type Box, type Page } from '../design/model'
import type { PictureAssets } from '../pictures/assets'
import { ALIGNMENTS, alignChosen, distributeChosen, type Alignment } from '../view/actions'
import { activePage, replacePicture } from '../view/add'
import { SHAPES } from '../view/view'
import { useHand, useView, useDesign, type Step } from '../openDesign'
import { Brand } from './Brand'
import { Choose, NumberOf, Toggle, alike, differ } from './fields'
import { PaintField, type Picked } from './PaintField'
import { TextFields } from './TextFields'
import { usePictureFiles } from './usePictureFiles'

const ALIGN_ICONS: Readonly<Record<Alignment, IconComponent>> = {
  alignLeft: AlignStartVerticalIcon,
  alignCenter: AlignCenterVerticalIcon,
  alignRight: AlignEndVerticalIcon,
  alignTop: AlignStartHorizontalIcon,
  alignMiddle: AlignCenterHorizontalIcon,
  alignBottom: AlignEndHorizontalIcon,
}
const BLENDS = ['normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'colorBurn', 'colorDodge', 'softLight', 'hardLight', 'difference', 'exclusion', 'hue', 'saturation', 'color', 'luminosity'] as const
const DASHES = ['solid', 'dash', 'shortDash', 'longDash', 'dot', 'dashDot'] as const
const SHADOW: Shadow = { color: { rgb: '#000000', alpha: 0.25 }, blur: 24, distance: 8, angle: 90 }

const fillOf = (picked: Picked) => ('swatch' in picked ? { fillSwatch: picked.swatch } : 'paint' in picked ? { fill: picked.paint } : { fill: { none: true } })

export function Properties({ assets }: { assets: PictureAssets | null }) {
  const { readOnly, t } = useDesign()
  const selected = useView((now) => now.selected)
  const details = useDetails(selected)
  const page = activePage(useDesign())
  useView((now) => now.page)
  return (
    <Panel side="right" width={296} testId="design-properties" aria-label={t('panel.properties')}>
      <fieldset className="design-fields" disabled={readOnly}>
        {selected.length > MOST ? <p className="design-note" data-testid="design-too-many">{t('chosen.most', { count: selected.length, most: MOST })}</p> : null}
        {selected.length && details?.length ? <LayerFields key={selected.join(' ')} details={details} assets={assets} /> : null}
        {!selected.length && page ? <PageFields key={page.id} page={page} /> : null}
      </fieldset>
    </Panel>
  )
}

function PageFields({ page }: { page: Page }) {
  const { design, run, view, morePages, t } = useDesign()
  const hand = useHand()
  const source = pageOf(design, page.source ?? null)
  const size = (side: 'width' | 'height') => (value: number, final: boolean) => hand.change([{ command: 'page.set', params: { id: page.id, ...page.size, [side]: value } }], final)
  return (
    <>
      <PanelSection id="panel:page" title={t('panel.page')} testId="design-page-fields">
        <TextInput size="sm" aria-label={t('name')} value={page.name} maxLength={200} onCommit={(name) => name.trim() && name !== page.name && void run('page.rename', { id: page.id, name: name.trim() })} data-testid="design-page-name" />
        <div className="design-pair">
          <PageSide label={t('width')} value={page.size.width} onSet={size('width')} testId="design-page-width" />
          <PageSide label={t('height')} value={page.size.height} onSet={size('height')} testId="design-page-height" />
        </div>
        <PaintField
          label={t('page.background')}
          paint={page.fillSwatch ? { color: design.swatches.find(({ id }) => id === page.fillSwatch)?.color ?? { rgb: '#FFFFFF' } } : page.fill?.none ? null : (page.fill ?? { color: { rgb: '#FFFFFF' } })}
          {...(page.fillSwatch ? { swatch: page.fillSwatch } : {})}
          gradient
          none
          onPick={(picked, final) => hand.change([{ command: 'page.set', params: { id: page.id, ...fillOf(picked) } }], final)}
          testId="design-page-fill"
        />
        {source ? <p className="design-note">{t('page.follows', { name: source.name })}</p> : null}
        {morePages ? (
          <Button size="sm" variant="secondary" onClick={() => view.set({ sizes: { kind: 'adapt', page: source?.id ?? page.id } })} data-testid="design-another-size">
            <ScalingIcon size={14} /> {t('page.anotherSize')}
          </Button>
        ) : null}
      </PanelSection>
      <Brand />
    </>
  )
}

function PageSide({ label, value, onSet, testId }: { label: string; value: number; onSet: (value: number, final: boolean) => void; testId: string }) {
  return <NumberOf label={label} details={[{ drawn: {} } as Detail]} of={() => value} min={1} max={20000} precision={0} onSet={onSet} testId={testId} />
}

function LayerFields({ details, assets }: { details: readonly Detail[]; assets: PictureAssets | null }) {
  const openDesign = useDesign()
  const { design, t } = openDesign
  const hand = useHand()
  const [one] = details
  if (!one) return null
  const single = details.length === 1
  const ids = details.map(({ id }) => id)
  const kind = alike(details, (detail) => detail.kind)
  const layers = ids.flatMap((id) => design.layers.get(id) ?? [])
  const holders = layers.map((layer) => laidOutBy(design, layer))

  /** Gives every one of them what they all take. */
  const all = (look: Record<string, unknown>, final: boolean) => hand.change([{ command: 'layer.set', params: { ids, ...look } }], final)
  /** Gives each what only its kind takes. */
  const each = (step: () => Record<string, unknown>, final: boolean) => hand.change(details.filter((detail) => detail.kind !== 'group').map((detail): Step => ({ command: `${detail.kind}.set`, params: { id: detail.id, ...step() } })), final)
  const side = (name: keyof Box) => (value: number, final: boolean) => {
    // A group and a QR code are scaled; the sides of the others are their own.
    const scales = (detail: Detail) => (name === 'width' || name === 'height') && (detail.kind === 'group' || detail.kind === 'code')
    hand.change([...giving(details.filter((detail) => !scales(detail)), () => ({ frame: { [name]: value } })), ...details.filter(scales).map(({ id }): Step => ({ command: 'layer.resize', params: { id, [name]: value } }))], final)
  }

  const fill = alike(details, ({ drawn }) => drawn.fill)
  const fillSwatch = alike(details, (detail) => detail.fillSwatch)
  const stroke = alike(details, ({ drawn }) => drawn.stroke)
  const strokeSwatch = alike(details, (detail) => detail.strokeSwatch)
  const shadow = alike(details, ({ drawn }) => drawn.effects?.shadow)
  const giveStroke = (change: Partial<Stroke>, final: boolean, more: Record<string, unknown> = {}) => hand.change(giving(details, ({ drawn }) => ({ stroke: { color: { rgb: '#111827' }, width: 2, ...drawn.stroke, ...change }, ...more })), final)
  const giveShadow = (change: Partial<Shadow>, final: boolean) => hand.change(giving(details, ({ drawn }) => ({ effects: { ...drawn.effects, shadow: { ...SHADOW, ...drawn.effects?.shadow, ...change } } })), final)
  const sized = single && (one.kind === 'text' || (one.kind === 'frame' && one.layout) || holders[0])

  return (
    <>
      <div className="design-arrange" role="group" aria-label={t('panel.arrange')}>
        {ALIGNMENTS.map(({ name }) => (
          <IconButton key={name} icon={ALIGN_ICONS[name]} label={t(`arrange.${name}`)} size="sm" onClick={() => void alignChosen(openDesign, name)} data-testid={`design-${name}`} />
        ))}
        {details.length > 2 ? (
          <>
            <IconButton icon={DistributeSpacingHorizontalIcon} label={t('arrange.distributeAcross')} size="sm" onClick={() => void distributeChosen(openDesign, 'horizontal')} data-testid="design-distribute-across" />
            <IconButton icon={DistributeSpacingVerticalIcon} label={t('arrange.distributeDown')} size="sm" onClick={() => void distributeChosen(openDesign, 'vertical')} data-testid="design-distribute-down" />
          </>
        ) : null}
      </div>
      <PanelSection id="panel:place" title={t('panel.place')} testId="design-place">
        <div className="design-pair">
          <NumberOf label="X" details={details} of={({ frame }) => frame.x} disabled={holders.some(Boolean)} onSet={side('x')} testId="design-x" />
          <NumberOf label="Y" details={details} of={({ frame }) => frame.y} disabled={holders.some(Boolean)} onSet={side('y')} testId="design-y" />
          <NumberOf label={t('width')} details={details} of={({ frame }) => frame.width} min={1} onSet={side('width')} testId="design-width" />
          <NumberOf label={t('height')} details={details} of={({ frame }) => frame.height} min={0} disabled={kind === 'code'} onSet={side('height')} testId="design-height" />
          <NumberOf label={t('rotation')} details={details} of={(detail) => detail.rotation ?? 0} unit="°" onSet={(rotation, final) => all({ rotation }, final)} testId="design-rotation" />
          <NumberOf label={t('opacity')} details={details} of={(detail) => Math.round((detail.opacity ?? 1) * 100)} min={0} max={100} unit="%" onSet={(value, final) => all({ opacity: value / 100 }, final)} testId="design-opacity" />
        </div>
        {sized
          ? (['horizontal', 'vertical'] as const).map((which) => (
              <Choose
                key={which}
                label={t(`sizing.${which}`)}
                value={one.sizing?.[which] ?? 'fixed'}
                choices={[['fixed', t('sizing.fixed')], ...(one.kind === 'text' || one.layout ? [['hug', t('sizing.hug')] as const] : []), ...(holders[0] ? [['fill', t('sizing.fill')] as const] : [])]}
                onChange={(mode) => all({ sizing: { horizontal: 'fixed', vertical: 'fixed', ...one.sizing, [which]: mode } }, true)}
                testId={`design-sizing-${which}`}
              />
            ))
          : null}
      </PanelSection>
      {kind === 'text' ? <TextFields details={details} /> : null}
      {kind === 'image' && single ? <PictureFields detail={one} assets={assets} onSet={(params, final) => each(() => params, final)} /> : null}
      {kind === 'code' && single ? (
        <PanelSection id="panel:code" title={t('panel.code')} testId="design-code">
          <TextInput size="sm" aria-label={t('code.text')} value={one.text ?? ''} onCommit={(text) => text && text !== one.text && each(() => ({ text }), true)} data-testid="design-code-text" />
          <p className="design-note">{t('code.hint')}</p>
        </PanelSection>
      ) : null}
      {kind === 'frame' && single ? <FrameFields detail={one} onSet={(params, final) => each(() => params, final)} /> : null}
      <PanelSection id="panel:look" title={t('panel.look')} testId="design-look">
        {kind === 'shape' && single && one.frame.height > 0 ? (
          <Choose label={t('shape.outline')} value={one.geometry?.preset ?? 'rect'} choices={SHAPES.filter((shape) => shape !== 'line').map((shape) => [shape as string, t(`shape.${shape}`)] as const)} onChange={(preset) => each(() => ({ geometry: { preset } }), true)} testId="design-outline" />
        ) : null}
        {kind === 'group' || layers.every(({ frame, kind: of }) => of === 'shape' && frame.height === 0) ? null : (
          <PaintField label={t('fill')} paint={fill?.none ? null : (fill ?? null)} {...(fillSwatch ? { swatch: fillSwatch } : {})} mixed={differ(details, ({ drawn }) => drawn.fill)} gradient none onPick={(picked, final) => all(fillOf(picked), final)} testId="design-fill" />
        )}
        {kind === 'group' ? null : (
          <PaintField
            label={t('stroke')}
            paint={stroke?.color ? { color: stroke.color } : null}
            {...(strokeSwatch ? { swatch: strokeSwatch } : {})}
            mixed={differ(details, ({ drawn }) => drawn.stroke?.color)}
            none
            onPick={(picked, final) => {
              if ('none' in picked) all({ stroke: null, strokeSwatch: null }, final)
              else if ('swatch' in picked) giveStroke({}, final, { strokeSwatch: picked.swatch })
              else if (picked.paint.color) giveStroke({ color: picked.paint.color }, final, { strokeSwatch: null })
            }}
            testId="design-stroke"
          />
        )}
        {stroke ? (
          <>
            <NumberOf label={t('stroke.width')} details={details} of={({ drawn }) => drawn.stroke?.width} min={0} max={2000} onSet={(width, final) => giveStroke({ width }, final)} testId="design-stroke-width" />
            <Choose label={t('stroke.dash')} value={typeof stroke.dash === 'string' ? stroke.dash : 'solid'} choices={DASHES.map((dash) => [dash as string, t(`dash.${dash}`)] as const)} onChange={(dash) => giveStroke({ dash }, true)} testId="design-stroke-dash" />
          </>
        ) : null}
        {kind === 'group' ? null : (
          <NumberOf
            label={t('corners')}
            details={details}
            of={({ corners }) => corners?.topLeft ?? 0}
            min={0}
            max={10000}
            onSet={(radius, final) => each(() => ({ corners: { topLeft: radius, topRight: radius, bottomRight: radius, bottomLeft: radius } }), final)}
            testId="design-corners"
          />
        )}
        <Toggle label={t('shadow')} on={shadow !== undefined} onChange={(on) => (on ? giveShadow({}, true) : all({ effects: null }, true))} testId="design-shadow" />
        {shadow ? (
          <>
            <PaintField label={t('shadow.color')} paint={{ color: shadow.color ?? { rgb: '#000000' } }} onPick={(picked, final) => 'paint' in picked && picked.paint.color && giveShadow({ color: picked.paint.color }, final)} testId="design-shadow-color" />
            <div className="design-pair">
              <NumberOf label={t('shadow.blur')} details={details} of={() => shadow.blur} min={0} max={1000} onSet={(blur, final) => giveShadow({ blur }, final)} testId="design-shadow-blur" />
              <NumberOf label={t('shadow.distance')} details={details} of={() => shadow.distance} min={0} max={1000} onSet={(distance, final) => giveShadow({ distance }, final)} testId="design-shadow-distance" />
              <NumberOf label={t('angle')} details={details} of={() => shadow.angle} unit="°" onSet={(angle, final) => giveShadow({ angle }, final)} testId="design-shadow-angle" />
            </div>
          </>
        ) : null}
        <Choose label={t('blend')} value={alike(details, (detail) => detail.blendMode ?? 'normal') ?? null} mixed={differ(details, (detail) => detail.blendMode ?? 'normal')} choices={BLENDS.map((blend) => [blend as string, t(`blend.${blend}`)] as const)} onChange={(blendMode) => all({ blendMode }, true)} testId="design-blend" />
      </PanelSection>
    </>
  )
}

type Sets = (params: Record<string, unknown>, final: boolean) => void

function PictureFields({ detail, assets, onSet }: { detail: Detail; assets: PictureAssets | null; onSet: Sets }) {
  const openDesign = useDesign()
  const { t } = openDesign
  const ask = usePictureFiles()
  const { crop = {}, focus = { x: 0.5, y: 0.5 } } = detail
  const share = (value: number | undefined) => Math.round((value ?? 0) * 1000) / 10
  return (
    <PanelSection id="panel:picture" title={t('panel.picture')} testId="design-picture">
      <Button
        size="sm"
        variant="secondary"
        data-testid="design-replace"
        onClick={() =>
          void ask(false).then(([file]) => (file ? replacePicture(openDesign, assets, detail.id, file) : undefined))
        }
      >
        <ReplaceIcon size={14} /> {t('picture.replace')}
      </Button>
      <div className="design-pair">
        {(['x', 'y'] as const).map((axis) => (
          <NumberOf key={axis} label={t(`picture.focus.${axis}`)} details={[detail]} of={() => share(focus[axis])} min={0} max={100} unit="%" onSet={(value, final) => onSet({ focus: { ...focus, [axis]: value / 100 } }, final)} testId={`design-focus-${axis}`} />
        ))}
        {(['left', 'top', 'right', 'bottom'] as const).map((edge) => (
          <NumberOf key={edge} label={t(`picture.crop.${edge}`)} details={[detail]} of={() => share(crop[edge])} min={0} max={95} unit="%" onSet={(value, final) => onSet({ crop: { ...crop, [edge]: value / 100 } }, final)} testId={`design-crop-${edge}`} />
        ))}
      </div>
    </PanelSection>
  )
}

function FrameFields({ detail, onSet }: { detail: Detail; onSet: Sets }) {
  const { t } = useDesign()
  const { layout, clip } = detail
  const give = (change: Partial<Layout>, final: boolean) => onSet({ layout: { direction: 'horizontal', ...layout, ...change } }, final)
  return (
    <PanelSection id="panel:layout" title={t('panel.layout')} testId="design-layout">
      <Choose
        label={t('layout.direction')}
        value={layout?.direction ?? 'free'}
        choices={[['free', t('layout.free')], ['horizontal', t('layout.row')], ['vertical', t('layout.column')]]}
        onChange={(direction) => {
          if (direction === 'free') onSet({ layout: null }, true)
          // Words are put on one line only beside each other.
          else give({ direction, ...(direction === 'vertical' && layout?.align === 'baseline' ? { align: 'start' } : {}) }, true)
        }}
        testId="design-layout-direction"
      />
      {layout ? (
        <>
          <div className="design-pair">
            <NumberOf label={t('layout.gap')} details={[detail]} of={() => layout.gap ?? 0} min={0} max={10000} onSet={(gap, final) => give({ gap }, final)} testId="design-layout-gap" />
            <NumberOf label={t('layout.padding')} details={[detail]} of={() => layout.padding?.left ?? 0} min={0} max={10000} onSet={(room, final) => give({ padding: { left: room, top: room, right: room, bottom: room } }, final)} testId="design-layout-padding" />
          </div>
          <Choose
            label={t('layout.align')}
            value={layout.align ?? 'start'}
            choices={[['start', t('layout.start')], ['center', t('layout.center')], ['end', t('layout.end')], ...(layout.direction === 'horizontal' ? [['baseline', t('layout.baseline')] as const] : [])]}
            onChange={(align) => give({ align }, true)}
            testId="design-layout-align"
          />
          <Choose
            label={t('layout.distribute')}
            value={layout.distribute ?? 'start'}
            choices={[['start', t('layout.start')], ['center', t('layout.center')], ['end', t('layout.end')], ['spaceBetween', t('layout.spaceBetween')]]}
            onChange={(distribute) => give({ distribute }, true)}
            testId="design-layout-distribute"
          />
        </>
      ) : null}
      <Toggle label={t('frame.clip')} on={clip === true} onChange={(on) => onSet({ clip: on }, true)} testId="design-clip" />
    </PanelSection>
  )
}
