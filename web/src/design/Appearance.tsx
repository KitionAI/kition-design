/**
 * Appearance (2.3, upstream `panels/right/paints.rs` `appearance`): Show/Hide, a variable for
 * visibility, the Blend mode row toggle; mask type, opacity, corner radius (one, or per corner),
 * corner smoothing with "iOS", and the blend mode.
 */
import { useState } from 'react'
import { useDesignKit } from '../kit/hooks'
import { BlendIcon, CornerBottomLeftIcon, CornerBottomRightIcon, CornerTopLeftIcon, CornerTopRightIcon, DropletIcon, EyeIcon, EyeOffIcon, MaskIcon, ScanIcon, SquareRoundCornerIcon, UnlinkIcon, VariableIcon } from '@kition/tessera/icons/react'
import { Button, IconButton, MenuSelect, NumberField, type MenuSelectOption } from '@kition/tessera/ui'
import { fieldProps, iconLead, SectionHeader, DROPDOWN, dropdownTip } from '../ui'
import { useDesign, usePropField, useShortcutTip } from './hooks'
import { BindableField, COL, COL2, Line, Space, Sub, openVariables, useVariables } from './fields'
import { BLEND_MENU, blendKey, blendLabel, blendOf, common, hasCornerRadius, hasCornerSmoothing, hasIndependentCorners, opacityOf, radiiOf, round2, uniformRadius, visibleOf, type NodeJson } from './model'

/** Individual corners and the blend row are one toggle each for the whole panel (one state for the panel). */
const open = { corners: false, blend: false }

const MASK_TYPES = [
  ['alpha', 'Alpha'],
  ['vector', 'Vector'],
  ['luminance', 'Luminance'],
] as const

export function AppearanceSection() {
  const { t, run } = useDesignKit()
  const { nodes, ids, setProps } = useDesign()
  const tipFor = useShortcutTip()
  const variables = useVariables()
  const [corners, setCorners] = useState(open.corners)
  const [blendOpen, setBlendOpen] = useState(open.blend)
  const visible = common(nodes, visibleOf) ?? true
  const opOf = (n: NodeJson) => Math.round(opacityOf(n) * 100)
  const op = common(nodes, opOf)
  const opacity = usePropField(ids, 'opacity', { of: opOf, nodes, map: (v) => Math.min(1, Math.max(0, v / 100)) })
  const radiusOk = nodes.every(hasCornerRadius)
  const indepOk = radiusOk && nodes.every(hasIndependentCorners)
  const smoothOk = radiusOk && nodes.every(hasCornerSmoothing)
  const radiusOf = (n: NodeJson) => uniformRadius(n) ?? Math.max(...radiiOf(n))
  const r = common(nodes, (n) => {
    const u = uniformRadius(n)
    return u === null ? null : round2(u)
  })
  const radius = usePropField(ids, 'cornerRadius', { of: radiusOf, nodes, map: (v) => Math.max(0, v) })
  const clamp0 = { map: (v: number) => Math.max(0, v) }
  const cornerFields = {
    topLeftRadius: usePropField(ids, 'topLeftRadius', clamp0),
    topRightRadius: usePropField(ids, 'topRightRadius', clamp0),
    bottomLeftRadius: usePropField(ids, 'bottomLeftRadius', clamp0),
    bottomRightRadius: usePropField(ids, 'bottomRightRadius', clamp0),
  }
  const smoothing = usePropField(ids, 'cornerSmoothing', { map: (v) => Math.min(1, Math.max(0, v / 100)) })
  const blend = common(nodes, blendOf)
  const showBlend = blendOpen || (blend !== null && !['normal', 'passthrough'].includes(blendKey(blend)))
  const radii = common(nodes, radiiOf)
  const masks = nodes.length > 0 && nodes.every((n) => n.isMask)
  const maskType = common(nodes, (n) => n.maskType ?? 'alpha')
  const boundVisible = common(nodes, (n) => n.boundVariables?.visible ?? null)
  const bind = (variable: string | null) => void run('variable.bind', { ids, field: 'visible', variable })
  const blendOptions: MenuSelectOption[] = BLEND_MENU.map((label): MenuSelectOption => (label ? { value: label, label: t(label), testId: `design-design-blend-${blendKey(label)}` } : { separator: true }))

  return (
    <div data-testid="design-design-appearance">
      <SectionHeader
        title={t('Appearance')}
        actions={[
          { icon: visible ? EyeIcon : EyeOffIcon, label: t('Show/Hide'), tip: tipFor(t('Show/Hide'), 'object.toggleVisible'), onClick: () => void run('object.toggleVisible', { ids }), testId: 'design-design-visibility' },
          {
            icon: VariableIcon,
            label: t('Apply variable to visibility'),
            onClick: () => {
              const anchor = document.querySelector('[data-testid="design-design-visibility-variable"]')
              if (anchor) openVariables(ids, 'visible', 'boolean', anchor)
            },
            testId: 'design-design-visibility-variable',
          },
          {
            icon: BlendIcon,
            label: t('Blend mode'),
            onClick: () => {
              open.blend = !blendOpen
              setBlendOpen(!blendOpen)
            },
            testId: 'design-design-blend-toggle',
          },
        ]}
      />
      {boundVisible ? (
        <Line>
          <div className="design-field design-d-bound" style={{ width: COL2 }} data-tip={variables.find((v) => v.id === boundVisible)?.name}>
            <span className="design-d-bound-lead">
              <EyeIcon size={14} />
            </span>
            <span className="design-d-chip">{(variables.find((v) => v.id === boundVisible)?.name ?? boundVisible).split('/').pop()}</span>
            <IconButton size="3xs" icon={UnlinkIcon} iconSize={12} className="design-d-detach" label={t('Detach variable')} tooltip="none" data-tip={t('Detach variable')} onClick={() => bind(null)} />
          </div>
        </Line>
      ) : null}
      {masks ? (
        <>
          <Sub a={t('Mask')} />
          <Line>
            <MenuSelect {...DROPDOWN} checks={false} value={maskType} icon={MaskIcon} options={MASK_TYPES.map(([value, label]) => ({ value, label: t(label) }))} mixed={maskType === null} onChange={(value) => setProps({ maskType: value })} width={COL2} label={t('Mask')} testId="design-design-mask-type" data={dropdownTip(MASK_TYPES.map(([value, label]) => ({ value, label: t(label) })), maskType)} />
          </Line>
        </>
      ) : null}
      <Sub a={t('Opacity')} b={radiusOk ? t('Corner radius') : null} />
      <Line>
        <BindableField ids={ids} nodes={nodes} field="opacity" {...fieldProps(op, { suffix: '%' })} {...iconLead(DropletIcon, t('Opacity'))} mixed={op === null} min={0} max={100} width={COL} {...opacity} testId="design-design-opacity" />
        {radiusOk ? <BindableField ids={ids} nodes={nodes} field="cornerRadius" {...fieldProps(r)} {...iconLead(SquareRoundCornerIcon, t('Corner radius'))} mixed={r === null} min={0} width={COL} {...radius} testId="design-design-radius" /> : null}
        {radiusOk && smoothOk ? (
          <IconButton
            size="2xs"
            icon={ScanIcon}
            label={indepOk ? t('Individual corners') : t('Corner smoothing')}
            data-tip={indepOk ? t('Individual corners') : t('Corner smoothing')}
            pressed={corners}
            onClick={() => {
              open.corners = !corners
              setCorners(!corners)
            }}
            data-testid="design-design-corners-individual"
            tooltip="none"
          />
        ) : null}
      </Line>
      {smoothOk && corners ? (
        <>
          {indepOk
            ? (
                [
                  [
                    ['topLeftRadius', 'Top left radius', CornerTopLeftIcon, 0],
                    ['topRightRadius', 'Top right radius', CornerTopRightIcon, 1],
                  ],
                  [
                    ['bottomLeftRadius', 'Bottom left radius', CornerBottomLeftIcon, 3],
                    ['bottomRightRadius', 'Bottom right radius', CornerBottomRightIcon, 2],
                  ],
                ] as const
              ).map((pair, row) => (
                <Line key={row}>
                  {pair.map(([key, name, icon, k]) => (
                    <BindableField key={key} ids={ids} nodes={nodes} field={key} {...fieldProps(radii ? radii[k] : null)} {...iconLead(icon, t(name))} mixed={radii === null} min={0} width={COL} {...cornerFields[key]} testId={`design-design-${key}`} />
                  ))}
                </Line>
              ))
            : null}
          <Sub a={t('Corner smoothing')} />
          <Line>
            <NumberField
              {...fieldProps(common(nodes, (n) => Math.round((n.cornerSmoothing ?? 0) * 100)), { suffix: '%' })}
              mixed={common(nodes, (n) => n.cornerSmoothing ?? 0) === null}
              min={0}
              max={100}
              width={COL}
              label={t('Corner smoothing')}
              lead={false}
              {...smoothing}
              testId="design-design-smoothing"
            />
            <Button size="2xs" data-tip={t('Set corner smoothing to 60%')} onClick={() => setProps({ cornerSmoothing: 0.6 })} data-testid="design-design-smoothing-ios">
              {t('iOS')}
            </Button>
          </Line>
        </>
      ) : null}
      {showBlend ? (
        <>
          <Sub a={t('Blend mode')} />
          <Line>
            <MenuSelect {...DROPDOWN} checks={false} value={blend === null ? null : blendLabel(blend)} mixed={blend === null} placeholder={blend ? t(blendLabel(blend)) : undefined} icon={BlendIcon} options={blendOptions} width={COL2} menuWidth={200} label={t('Blend mode')} onChange={(label) => setProps({ blend: label })} testId="design-design-blend" />
          </Line>
        </>
      ) : null}
      <Space />
    </div>
  )
}
