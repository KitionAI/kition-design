/**
 * Position (2.3 "Position", upstream `panels/right.rs` `position`): alignment and distribution, X
 * and Y (frame-relative), the absolute-position toggle in auto layout, rotation with Rotate 90°
 * and the flips, and the constraint dropdowns. Disabled inside instances.
 */
import { useRef, useState } from 'react'
import { useDesignKit } from '../kit/hooks'
import { useLiveNodes } from '../kit/gesture'
import { IconButton, Segmented, ContextMenu, MenuSelect, NumberField } from '@kition/tessera/ui'
import { fieldProps, iconLead, leadTip, menuRows, SectionHeader, DROPDOWN, dropdownTip, tipped } from '../ui'
import { useDesign, usePropField, useShortcutTip } from './hooks'
import { COL, Line, Space, Sub } from './fields'
import { common, round2, shownRotation } from './model'
import { AlignCenterHorizontalIcon, AlignCenterVerticalIcon, AlignEndHorizontalIcon, AlignEndVerticalIcon, AlignStartHorizontalIcon, AlignStartVerticalIcon, AngleIcon, DistributeSpacingHorizontalIcon, FlipHorizontalIcon, FlipVerticalIcon, LayoutFreeformIcon, RotateCwIcon } from '@kition/tessera/icons/react'
import { menuReturn } from '../kit/focus'

const H_CONSTRAINTS = [
  ['left', 'Left'],
  ['right', 'Right'],
  ['leftRight', 'Left & right'],
  ['center', 'Center'],
  ['scale', 'Scale'],
] as const
const V_CONSTRAINTS = [
  ['top', 'Top'],
  ['bottom', 'Bottom'],
  ['topBottom', 'Top & bottom'],
  ['center', 'Center'],
  ['scale', 'Scale'],
] as const

export function PositionSection() {
  const { t, run } = useDesignKit()
  const design = useDesign()
  const { answer, ids, setProps } = design
  // X, Y and rotation follow a drag on the canvas (the engine's answers, kit/gesture.ts).
  const nodes = useLiveNodes(design.nodes)
  const tipFor = useShortcutTip()
  const nested = answer.insideInstance === true
  const canAlign = answer.canAlign !== false
  const xOf = (n: (typeof nodes)[number]) => round2(n.x ?? 0)
  const yOf = (n: (typeof nodes)[number]) => round2(n.y ?? 0)
  const rotOf = (n: (typeof nodes)[number]) => round2(shownRotation(n.rotation ?? 0))
  const x = usePropField(ids, 'x', { of: xOf, nodes })
  const y = usePropField(ids, 'y', { of: yOf, nodes })
  const rot = usePropField(ids, 'rotation', { map: shownRotation, of: rotOf, nodes })
  const xs = common(nodes, xOf)
  const ys = common(nodes, yOf)
  const rs = common(nodes, rotOf)
  const parentAl = answer.allParentsAutoLayout === true
  const absolute = common(nodes, (n) => n.absolute === true) ?? false
  // Children of frames without auto layout (or ignoring it) carry constraints.
  const inFrame = nodes.every((n) => n.constraints !== undefined)
  const constraints = common(nodes, (n) => n.constraints ?? null)
  const distribute = useRef<HTMLSpanElement>(null)
  const [menu, setMenu] = useState(false)
  const align = (command: string) => void run(command, { ids })
  const disabledTip = nested ? t('Layers in an instance take their position from the main component') : undefined

  return (
    <>
      <SectionHeader title={t('Position')} />
      <div className="design-d-block" data-disabled={nested || undefined} data-tip={disabledTip} data-testid="design-design-position">
        <Sub a={t('Alignment')} />
        <Line>
          <span className="design-d-col3" data-tip={canAlign || nested ? undefined : t('A layer on its own aligns to its frame: select more layers, or one in a frame')}>
            <Segmented size="2xs" tooltip="none" className="design-segmented" label={t('Alignment')}
              value={null}
              disabled={nested || !canAlign}
              segments={tipped([
                { value: 'align.left', label: tipFor(t('Align left'), 'align.left'), icon: AlignStartVerticalIcon },
                { value: 'align.hcenter', label: tipFor(t('Align horizontal centers'), 'align.hcenter'), icon: AlignCenterVerticalIcon },
                { value: 'align.right', label: tipFor(t('Align right'), 'align.right'), icon: AlignEndVerticalIcon },
              ])}
              onChange={align}
              testId="design-design-align" groupTestId="design-design-align"
            />
          </span>
          <span className="design-d-col3">
            <Segmented size="2xs" tooltip="none" className="design-segmented" label={t('Alignment')}
              value={null}
              disabled={nested || !canAlign}
              segments={tipped([
                { value: 'align.top', label: tipFor(t('Align top'), 'align.top'), icon: AlignStartHorizontalIcon },
                { value: 'align.vcenter', label: tipFor(t('Align vertical centers'), 'align.vcenter'), icon: AlignCenterHorizontalIcon },
                { value: 'align.bottom', label: tipFor(t('Align bottom'), 'align.bottom'), icon: AlignEndHorizontalIcon },
              ])}
              onChange={align}
              testId="design-design-align" groupTestId="design-design-align"
            />
          </span>
          {ids.length > 2 ? (
            <span ref={distribute} className="design-d-anchor">
              <IconButton size="2xs" icon={DistributeSpacingHorizontalIcon} label={t('Distribute and tidy')} data-tip={t('Distribute and tidy')} disabled={nested} onClick={() => setMenu(true)} data-testid="design-design-distribute" tooltip="none" />
            </span>
          ) : null}
          {menu ? (
            <ContextMenu
              anchor={distribute.current}
              offset={2}
              portal
              returnFocus={menuReturn}
              onClose={() => setMenu(false)}
            >
              {menuRows([
                { label: t('Distribute horizontal spacing'), shortcut: tipFor('', 'distribute.horizontal').trim(), onSelect: () => align('distribute.horizontal') },
                { label: t('Distribute vertical spacing'), shortcut: tipFor('', 'distribute.vertical').trim(), onSelect: () => align('distribute.vertical') },
                { label: t('Tidy up'), shortcut: tipFor('', 'arrange.tidy').trim(), onSelect: () => align('arrange.tidy') },
              ])}
            </ContextMenu>
          ) : null}
        </Line>
        <Sub a={t('Position')} />
        <Line>
          <NumberField {...fieldProps(xs)} label="X" {...leadTip(t('X position'))} mixed={xs === null} width={COL} disabled={nested} {...x} testId="design-design-x" />
          <NumberField {...fieldProps(ys)} label="Y" {...leadTip(t('Y position'))} mixed={ys === null} width={COL} disabled={nested} {...y} testId="design-design-y" />
          {parentAl ? (
            <IconButton
              size="2xs"
              icon={LayoutFreeformIcon}
              label={absolute ? t('Use auto layout') : t('Ignore auto layout (absolute position)')}
              data-tip={absolute ? t('Use auto layout') : t('Ignore auto layout (absolute position)')}
              pressed={absolute}
              disabled={nested}
              onClick={() => setProps({ absolute: !absolute })}
              data-testid="design-design-absolute"
              tooltip="none"
            />
          ) : null}
        </Line>
        <Sub a={t('Rotation')} />
        <Line>
          <NumberField {...fieldProps(rs, { suffix: '°' })} {...iconLead(AngleIcon, t('Rotation'))} mixed={rs === null} width={COL} disabled={nested} {...rot} testId="design-design-rotation" />
          <span className="design-d-col3">
            <Segmented size="2xs" tooltip="none" className="design-segmented" label={t('Transform')}
              value={null}
              disabled={nested}
              segments={tipped([
                { value: 'object.rotateRight', label: t('Rotate 90° right'), icon: RotateCwIcon },
                { value: 'object.flipH', label: tipFor(t('Flip horizontal'), 'object.flipH'), icon: FlipHorizontalIcon },
                { value: 'object.flipV', label: tipFor(t('Flip vertical'), 'object.flipV'), icon: FlipVerticalIcon },
              ])}
              onChange={align}
              testId="design-design-transform" groupTestId="design-design-transform"
            />
          </span>
        </Line>
        {inFrame ? (
          <>
            <Sub a={t('Constraints')} />
            <Line>
              <MenuSelect
                {...DROPDOWN}
                checks={false}
                value={constraints?.horizontal ?? null}
                options={H_CONSTRAINTS.map(([value, label]) => ({ value, label: t(label) }))}
                onChange={(value) => setProps({ constraints: { horizontal: value } })}
                mixed={constraints?.horizontal == null}
                width={COL}
                disabled={nested}
                label={t('Horizontal constraint')}
                testId="design-design-constraint-h"
                data={dropdownTip(H_CONSTRAINTS.map(([value, label]) => ({ value, label: t(label) })), constraints?.horizontal ?? null)}
              />
              <MenuSelect
                {...DROPDOWN}
                checks={false}
                value={constraints?.vertical ?? null}
                options={V_CONSTRAINTS.map(([value, label]) => ({ value, label: t(label) }))}
                onChange={(value) => setProps({ constraints: { vertical: value } })}
                mixed={constraints?.vertical == null}
                width={COL}
                disabled={nested}
                label={t('Vertical constraint')}
                testId="design-design-constraint-v"
                data={dropdownTip(V_CONSTRAINTS.map(([value, label]) => ({ value, label: t(label) })), constraints?.vertical ?? null)}
              />
            </Line>
          </>
        ) : null}
      </div>
      <Space />
    </>
  )
}
