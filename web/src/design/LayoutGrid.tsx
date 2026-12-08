/**
 * Layout grid (2.3, upstream `panels/right/effects.rs` `grids`): shown when every layer is
 * frame-like. A row per grid, the last first (settings toggle, kind, visibility, remove), and the
 * open grid's settings inline: size, or count, type, width, margin or offset, gutter; and colour.
 */
import { useState } from 'react'
import { dispatchUiRequests } from '../kit/requests'
import { useDesignKit } from '../kit/hooks'
import { IconButton, MenuSelect, NumberField, TextInput } from '@kition/tessera/ui'
import { committed, DROPDOWN, fieldProps, SectionHeader } from '../ui'
import { useCommandField, useDesign } from './hooks'
import { BindableField, COL, Line, Sub } from './fields'
import { alphaOf, common, hexOf, isFrameLike, parseHex, type LayoutGrid } from './model'
import { BLACK, colorJson, cssColor, readColor } from '../paint/color'
import { EyeIcon, EyeOffIcon, Grid3x3Icon, MinusIcon, PlusIcon, StylesIcon } from '@kition/tessera/icons/react'
import { fieldDone } from '../kit/focus'

/** Which grids' settings are open (by index; one set for the panel). */
const openGrids = new Set<number>()

const DEFAULTS: Record<LayoutGrid['kind'], LayoutGrid> = {
  grid: { kind: 'grid', size: 10, count: 5, gutter: 20, offset: 0, align: 'stretch', color: { rgb: '#FF0000', alpha: 0.1 } },
  columns: { kind: 'columns', size: 0, count: 5, gutter: 20, offset: 0, align: 'stretch', color: { rgb: '#FF0000', alpha: 0.1 } },
  rows: { kind: 'rows', size: 0, count: 5, gutter: 20, offset: 0, align: 'stretch', color: { rgb: '#FF0000', alpha: 0.1 } },
}

const autoCount = (g: LayoutGrid) => g.count === 0 && g.align !== 'stretch'

export function LayoutGridSection() {
  const { t, run } = useDesignKit()
  const { nodes, ids } = useDesign()
  const [, redraw] = useState(0)
  if (!nodes.length || !nodes.every(isFrameLike)) return null
  const list = common(nodes, (n) => n.grids ?? [])
  const empty = !list || list.length === 0
  const label = (g: LayoutGrid) =>
    g.kind === 'grid' ? t('Grid ({size})', { size: g.size }) : autoCount(g) ? t(g.kind === 'columns' ? 'Auto columns' : 'Auto rows') : t(g.kind === 'columns' ? '{n} columns' : '{n} rows', { n: Math.max(1, g.count) })
  const write = (next: LayoutGrid[]) => void run('node.set', { ids, props: { grids: next } })
  const change = (i: number, f: (g: LayoutGrid) => LayoutGrid) => (list ? list.map((g, k) => (k === i ? f(g) : g)) : [])
  return (
    <div data-testid="design-design-grids">
      <SectionHeader
        title={t('Layout grid')}
        dim={empty}
        dimAction={1}
        actions={[
          { icon: StylesIcon, label: t('Styles'), onClick: () => dispatchUiRequests([{ kind: 'stylePicker.open', data: { ids, slot: 'grid' } }]), testId: 'design-design-grid-styles' },
          { icon: PlusIcon, label: t('Add layout grid'), onClick: () => void run('grid.add', { ids }), testId: 'design-design-grid-add' },
        ]}
      />
      {(list ?? [])
        .map((g, i) => ({ g, i }))
        .reverse()
        .map(({ g, i }) => (
          <div key={i}>
            {/* Upstream's dropdown is the room after the button less 56, so the row runs 8 px into the right padding. */}
            <Line style={{ paddingRight: 8 }}>
              <IconButton
                size="2xs"
                icon={Grid3x3Icon}
                label={t('Layout grid settings')}
                data-tip={t('Layout grid settings')}
                pressed={openGrids.has(i)}
                onClick={() => {
                  if (openGrids.has(i)) openGrids.delete(i)
                  else openGrids.add(i)
                  redraw((v) => v + 1)
                }}
                data-testid={`design-design-grid-${i}-settings`}
                tooltip="none"
              />
              <span className="design-d-grow">
                <MenuSelect
                  {...DROPDOWN}
                  checks={false}
                  value={g.kind}
                  options={(['grid', 'columns', 'rows'] as const).map((kind) => ({ value: kind, label: t(kind === 'grid' ? 'Grid' : kind === 'columns' ? 'Columns' : 'Rows'), buttonLabel: kind === g.kind ? label(g) : undefined }))}
                  width="100%"
                  menuWidth={220}
                  label={t('Layout grid')}
                  onChange={(kind) => write(change(i, () => DEFAULTS[kind]))}
                  testId={`design-design-grid-${i}-kind`}
                />
              </span>
              <IconButton size="2xs" icon={!g.hidden ? EyeIcon : EyeOffIcon} label={t('Toggle')} data-tip={t('Toggle')} onClick={() => write(change(i, (x) => ({ ...x, hidden: !x.hidden })))} data-testid={`design-design-grid-${i}-visible`} tooltip="none" />
              <IconButton
                size="2xs"
                icon={MinusIcon}
                label={t('Remove')}
                data-tip={t('Remove')}
                onClick={() => {
                  void run('grid.remove', { ids, index: i })
                  openGrids.delete(i)
                }}
                data-testid={`design-design-grid-${i}-remove`}
                tooltip="none"
              />
            </Line>
            {openGrids.has(i) && list ? <GridSettings list={list} index={i} grid={g} /> : null}
          </div>
        ))}
    </div>
  )
}

function GridSettings({ list, index, grid: g }: { list: LayoutGrid[]; index: number; grid: LayoutGrid }) {
  const { t, run } = useDesignKit()
  const { nodes, ids } = useDesign()
  const set = (f: (x: LayoutGrid) => LayoutGrid) => ({ command: 'node.set', params: { ids, props: { grids: list.map((x, k) => (k === index ? f(x) : x)) } } })
  const apply = (f: (x: LayoutGrid) => LayoutGrid) => {
    const { command, params } = set(f)
    void run(command, params)
  }
  const size = useCommandField((v) => set((x) => ({ ...x, size: Math.max(1, v) })))
  const offset = useCommandField((v) => set((x) => ({ ...x, offset: Math.max(0, v) })))
  const gutter = useCommandField((v) => set((x) => ({ ...x, gutter: Math.max(0, v) })))
  const count = useCommandField((v) => set((x) => ({ ...x, count: Math.round(Math.min(1000, Math.max(x.align === 'stretch' ? 1 : 0, v))) })))
  const alpha = useCommandField((v) => set((x) => ({ ...x, color: colorJson({ ...(readColor(x.color) ?? BLACK), a: Math.min(1, Math.max(0, v / 100)) }) })))
  const field = (name: string, value: number, actions: typeof size) => <BindableField ids={ids} nodes={nodes} field={`layoutGrids/${index}/${name}`} {...fieldProps(value)} label={t(name)} lead={false} width={COL} {...actions} testId={`design-design-grid-${index}-${name}`} />
  const cols = g.kind === 'columns'
  const names = cols ? ['Stretch', 'Left', 'Center', 'Right'] : ['Stretch', 'Top', 'Center', 'Bottom']
  const aligns = ['stretch', 'min', 'center', 'max'] as const
  const span = cols ? t('Width') : t('Height')
  return (
    <div data-testid={`design-design-grid-${index}-panel`}>
      {g.kind === 'grid' ? (
        <>
          <Sub a={t('Size')} />
          <Line>{field('size', g.size, size)}</Line>
        </>
      ) : (
        <>
          <Sub a={t('Count')} b={t('Type')} />
          <Line>
            <BindableField ids={ids} nodes={nodes} field={`layoutGrids/${index}/count`} {...fieldProps(autoCount(g) ? null : Math.max(1, g.count), { precision: 0 })} placeholder={g.align === 'stretch' ? '' : t('Auto')} label={t('Count')} lead={false} width={COL} {...count} testId={`design-design-grid-${index}-count`} />
            <MenuSelect
              {...DROPDOWN}
              value={aligns.includes(g.align) ? g.align : 'stretch'}
              options={aligns.map((a, k) => ({ value: a, label: t(names[k]) }))}
              width={COL}
              label={t('Type')}
              onChange={(a) => apply((x) => ({ ...x, align: a, size: a !== 'stretch' && !(x.size > 0) ? 60 : x.size, count: a === 'stretch' ? Math.max(1, x.count) : x.count }))}
              testId={`design-design-grid-${index}-align`}
            />
          </Line>
          {g.align === 'stretch' ? (
            <>
              <Sub a={span} b={t('Margin')} />
              <Line>
                <NumberField {...fieldProps(null)} label={span} leadScrub={false} placeholder={t('Auto')} disabled width={COL} onChange={committed(() => undefined)} />
                {field('offset', g.offset, offset)}
              </Line>
              <Sub a={t('Gutter')} />
              <Line>{field('gutter', g.gutter, gutter)}</Line>
            </>
          ) : g.align === 'center' ? (
            <>
              <Sub a={span} b={t('Gutter')} />
              <Line>
                {field('size', g.size, size)}
                {field('gutter', g.gutter, gutter)}
              </Line>
            </>
          ) : (
            <>
              <Sub a={span} b={t('Offset')} />
              <Line>
                {field('size', g.size, size)}
                {field('offset', g.offset, offset)}
              </Line>
              <Sub a={t('Gutter')} />
              <Line>{field('gutter', g.gutter, gutter)}</Line>
            </>
          )}
        </>
      )}
      <Sub a={t('Color')} />
      <Line>
        <span className="design-d-swatch design-d-swatch-16" style={{ ['--swatch' as string]: 'transparent', backgroundImage: `linear-gradient(to right, #${hexOf(g.color)} 50%, ${cssColor(readColor(g.color) ?? BLACK)} 50%), repeating-conic-gradient(#d9d9d9 0 25%, #ffffff 0 50%)`, backgroundSize: 'auto, 6px 6px' }} />
        <TextInput
          size="2xs"
          value={hexOf(g.color)}
          width={80}
          aria-label={t('Color')}
          onCommit={(text) => {
            const c = parseHex(text)
            if (c) apply((x) => ({ ...x, color: colorJson({ ...c, a: alphaOf(x.color) }) }))
          }}
          data-testid={`design-design-grid-${index}-hex`}
          mode="property"
          onDone={fieldDone}
        />
        <NumberField {...fieldProps(Math.round(alphaOf(g.color) * 100), { suffix: '%' })} label={t('Opacity')} lead={false} width={56} min={0} max={100} {...alpha} testId={`design-design-grid-${index}-alpha`} />
      </Line>
    </div>
  )
}
