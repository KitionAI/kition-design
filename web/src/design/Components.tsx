/**
 * The component blocks under the selection header (2.3 "Components", upstream
 * `panels/component_panel.rs`): Combine as variants for several main components; a component's or
 * set's properties (create, rename, default, delete, variant values, preferred components), Add
 * variant and Description; an instance's swap, actions and property values; a layer inside an
 * instance's overrides; a slot's fill menu; and a layer inside a main component's property binding.
 */
import { useDesignKit, useInspect, useQuery } from '../kit/hooks'
import { ComponentIcon, ComponentSetIcon, DiamondIcon, EllipsisIcon, EyeIcon, MinusIcon, PlusIcon, RotateCcwIcon, SquareDashedPlusIcon, TypeIcon, UnlinkIcon, XIcon, type IconComponent } from '@kition/tessera/icons/react'
import { Checkbox, IconButton, MenuButton, MenuSelect, TextInput, Textarea } from '@kition/tessera/ui'
import { DROPDOWN, menuRows, Note, Separator, useDropdownButton, type MenuEntry } from '../ui'
import { useDesign, useShortcutTip } from './hooks'
import { ActionField, Line, Space, menuHeading, useMenu } from './fields'
import type { NodeJson } from './model'
import { fieldDone } from '../kit/focus'

/** The value prefix of an instance-swap property's Preferred rows (the same component is offered under All components too). */
const PREFERRED = 'preferred:'

type Prop = { name: string; kind: 'variant' | 'boolean' | 'text' | 'instanceSwap' | 'slot'; default?: unknown; options?: string[]; value?: unknown; preferred?: number[] }
type PropsAnswer = { component: number | null; set: number | null; conflicts: unknown[]; properties: Prop[] }
type ComponentEntry = { id: number; name: string; page: number; type: string; folder?: string[] }

const TYPE_ICON: Record<Prop['kind'], IconComponent> = { boolean: EyeIcon, text: TypeIcon, instanceSwap: DiamondIcon, variant: ComponentSetIcon, slot: SquareDashedPlusIcon }

/** A component property's type icon. */
function PropTypeIcon({ type, size, className }: { type: Prop['kind']; size: number; className?: string }) {
  const Glyph = TYPE_ICON[type]
  return <Glyph size={size} className={className} />
}

/** Local components and sets; `swappable` leaves out the variants inside sets (swap menus list their sets). */
function useLocalComponents() {
  const all = useQuery<ComponentEntry[]>('components') ?? []
  const sets = new Set(all.filter((c) => c.type === 'COMPONENT_SET').map((c) => c.name))
  const swappable = all.filter((c) => c.type === 'COMPONENT_SET' || !(c.folder?.length && sets.has(c.folder[c.folder.length - 1])))
  return { all, swappable }
}

export function ComponentBlocks() {
  const { answer, nodes } = useDesign()
  if (nodes.length > 1) return <Combine />
  const n = nodes[0]
  if (!n) return null
  const nested = n.insideInstance === true
  // The main component a layer sits in (its properties can control the layer).
  const owner = answer.component?.owningComponent ?? null
  return (
    <>
      {n.type === 'INSTANCE' ? <InstanceBlock node={n} nested={nested} /> : null}
      {n.type === 'COMPONENT' || n.type === 'COMPONENT_SET' ? (
        <>
          <PropertiesBlock node={n} />
          <Description node={n} />
        </>
      ) : null}
      {nested && n.slot ? <SlotBlock node={n} /> : null}
      {n.type !== 'INSTANCE' && nested ? <Overrides node={n} /> : null}
      {n.type !== 'COMPONENT' && n.type !== 'COMPONENT_SET' && !nested && owner !== null && owner !== n.id ? <BindBlock node={n} owner={owner} /> : null}
    </>
  )
}

function Combine() {
  const { strings, run } = useDesignKit()
  const { answer, ids } = useDesign()
  if (answer.canCombineVariants !== true) return null
  return (
    <Line>
      <ActionField label={strings.command('component.combineVariants', 'Combine as variants')} icon={ComponentSetIcon} width={160} onClick={() => void run('component.combineVariants', { ids })} testId="design-design-combine" />
    </Line>
  )
}

/** A block's heading row (36 tall): the title and, at the right, its buttons. */
function Heading({ title, children }: { title: string; children?: React.ReactNode }) {
  return (
    <div className="design-row design-d-heading" style={{ height: 36 }}>
      <span className="design-d-heading-title">{title}</span>
      <span className="design-d-heading-actions">{children}</span>
    </div>
  )
}

function PropertiesBlock({ node }: { node: NodeJson }) {
  const { t, run } = useDesignKit()
  const answer = useQuery<PropsAnswer>('componentProperties', { id: node.id })
  const { all, swappable } = useLocalComponents()
  const canAddVariant = useDesign().answer.canAddVariant === true
  if (!answer) return null
  const owner = answer.set ?? answer.component ?? node.id
  const isSet = answer.set !== null
  const props = answer.properties
  const names = props.map((p) => p.name)
  const fresh = Array.from({ length: names.length + 1 }, (_, k) => `Property ${k + 1}`).find((name) => !names.includes(name)) ?? 'Property'
  const swapDefault = all.find((c) => c.id !== owner && c.id !== answer.component)?.id ?? null
  const create: MenuEntry[] = [
    { label: t('Variant'), onSelect: () => void run('component.addProperty', { id: owner, name: fresh, kind: 'variant', default: 'Default' }), testId: 'design-design-add-property-variant' },
    { label: t('Boolean'), onSelect: () => void run('component.addProperty', { id: owner, name: fresh, kind: 'boolean', default: true }), testId: 'design-design-add-property-boolean' },
    { label: t('Text'), onSelect: () => void run('component.addProperty', { id: owner, name: fresh, kind: 'text', default: 'Text' }), testId: 'design-design-add-property-text' },
    swapDefault === null
      ? { type: 'custom', render: () => <div className="design-d-menu-note design-tertiary">{t('Instance swap (no other component)')}</div> }
      : { label: t('Instance swap'), onSelect: () => void run('component.addProperty', { id: owner, name: fresh, kind: 'instanceSwap', default: swapDefault }) },
  ]
  const edit = (name: string, change: Record<string, unknown>) => void run('component.editProperty', { id: owner, name, ...change })
  const variants = props.filter((p) => p.kind === 'variant')
  const shared = props.filter((p) => p.kind !== 'variant')
  return (
    <div data-testid="design-design-properties">
      <Separator />
      <Heading title={t('Properties')}>
        <IconMenu icon={PlusIcon} label={t('Create component property')} items={create} menuWidth={180} testId="design-design-add-property" />
      </Heading>
      {!props.length ? <Note>{<span className="design-tertiary">{t('Add properties to make instances configurable')}</span>}</Note> : null}
      {isSet && answer.conflicts.length ? <div className="design-note design-d-warning">{t('Some variants have the same property values: give each one a unique combination')}</div> : null}
      {variants.map((p) => {
        const values = p.options ?? []
        const rows = []
        for (let i = 0; i < values.length; i += 3) rows.push(values.slice(i, i + 3))
        return (
          <div key={p.name}>
            <Line>
              <ComponentSetIcon size={14} className="design-d-component-icon" />
              <TextInput size="2xs" value={p.name} width={110} placeholder={t('Name')} onCommit={(newName) => newName && edit(p.name, { newName })} data-testid={`design-design-prop-${p.name}-name`} aria-label={t('Name')} mode="property" onDone={fieldDone} />
              <MenuSelect {...DROPDOWN} checks={false} value={String(p.default ?? values[0] ?? '')} placeholder={String(p.default ?? values[0] ?? '')} options={values.map((v) => ({ value: v, label: v }))} width={70} label={t('Default value (the top-left variant)')} data={{ tip: t('Default value (the top-left variant)') }} onChange={(v) => edit(p.name, { default: v })} />
              <IconButton size="2xs" icon={MinusIcon} label={t('Delete property')} data-tip={t('Delete property')} onClick={() => void run('component.deleteProperty', { id: owner, name: p.name })} data-testid={`design-design-prop-${p.name}-delete`} tooltip="none" />
            </Line>
            {rows.map((chunk, r) => (
              <Line key={r} h={30} style={{ paddingLeft: 38 }}>
                {chunk.map((value) => (
                  <TextInput size="2xs" key={value} value={value} width={62} onCommit={(newValue) => newValue && newValue !== value && edit(p.name, { value, newValue })} data-testid={`design-design-prop-${p.name}-value-${value}`} mode="property" onDone={fieldDone} />
                ))}
                {r === rows.length - 1 ? (
                  <IconButton
                    size="2xs"
                    icon={PlusIcon}
                    label={t('Add variant with a new value')}
                    data-tip={t('Add variant with a new value')}
                    onClick={() => void run('component.addVariant', { id: owner, property: p.name, value: Array.from({ length: values.length + 2 }, (_, k) => `Value ${k + values.length + 1}`).find((v) => !values.includes(v)) })}
                    data-testid={`design-design-prop-${p.name}-add-value`}
                    tooltip="none"
                  />
                ) : null}
              </Line>
            ))}
          </div>
        )
      })}
      {shared.map((p) => (
        <div key={p.name}>
          <Line>
            <PropTypeIcon type={p.kind} size={14} className="design-d-component-icon" />
            <TextInput size="2xs" value={p.name} width={96} placeholder={t('Name')} onCommit={(newName) => newName && edit(p.name, { newName })} data-testid={`design-design-prop-${p.name}-name`} aria-label={t('Name')} mode="property" onDone={fieldDone} />
            <span className="design-d-grow">
              {p.kind === 'boolean' ? <Checkbox size="2xs" checked={p.default === true} label={p.default === true ? t('True') : t('False')} onChange={(on) => edit(p.name, { default: on })} testId={`design-design-prop-${p.name}-default`} /> : null}
              {p.kind === 'text' ? <TextInput size="2xs" value={String(p.default ?? '')} width="100%" placeholder={t('Default')} onCommit={(v) => edit(p.name, { default: v })} data-testid={`design-design-prop-${p.name}-default`} aria-label={t('Default')} mode="property" onDone={fieldDone} /> : null}
              {p.kind === 'instanceSwap' ? (
                <MenuSelect
                  {...DROPDOWN}
                  value={String(p.default)}
                  placeholder={all.find((c) => c.id === Number(p.default))?.name ?? t('Missing')}
                  options={swappable.map((c) => ({ value: String(c.id), label: c.name }))}
                  width="100%"
                  menuWidth={200}
                  label={t('Default')}
                  onChange={(id) => edit(p.name, { default: Number(id) })}
                />
              ) : null}
            </span>
            <IconButton size="2xs" icon={MinusIcon} label={t('Delete property')} data-tip={t('Delete property')} onClick={() => void run('component.deleteProperty', { id: owner, name: p.name })} data-testid={`design-design-prop-${p.name}-delete`} tooltip="none" />
          </Line>
          {p.kind === 'instanceSwap' || p.kind === 'slot' ? (
            <Line h={30} style={{ paddingLeft: 38 }}>
              <PreferredMenu
                prop={p}
                slot={p.kind === 'slot'}
                components={all.filter((c) => c.id !== owner && c.id !== answer.component)}
                onChange={(preferred) => edit(p.name, { preferred })}
              />
            </Line>
          ) : null}
        </div>
      ))}
      {canAddVariant ? (
        <Line>
          <ActionField label={t('Add variant')} icon={PlusIcon} width={120} onClick={() => void run('component.addVariant', { id: owner })} testId="design-design-add-variant" />
        </Line>
      ) : null}
    </div>
  )
}

/** An instance-swap or slot property's preferred components: a check list of several. */
function PreferredMenu({ prop, slot, components, onChange }: { prop: Prop; slot: boolean; components: Array<{ id: number; name: string }>; onChange: (preferred: number[]) => void }) {
  const { t } = useDesignKit()
  const preferred = prop.preferred ?? []
  const menu = useDropdownButton({
    label: preferred.length ? t('{n} preferred components', { n: preferred.length }) : t('No preferred components'),
    width: '100%',
    tip: slot ? t('Offered first when filling the slot (any content is allowed)') : t('Offered first when swapping the instance (any component is allowed)'),
  })
  return (
    <MenuButton {...menu.props} minWidth={200}>
      {menuRows(
        components.map((c) => {
          const on = preferred.includes(c.id)
          return { label: c.name, checked: on, onSelect: () => onChange(on ? preferred.filter((x) => x !== c.id) : [...preferred, c.id]) }
        }),
      )}
    </MenuButton>
  )
}

/** A layer field's component property: bind one, create one, detach, make or remove a slot. */
function BindMenu({ label, items, testId }: { label: string; items: MenuEntry[]; testId: string }) {
  const { t } = useDesignKit()
  const menu = useDropdownButton({ label, width: 120, tip: t('Apply a component property'), testId })
  return (
    <MenuButton {...menu.props} minWidth={180}>
      {menuRows(items)}
    </MenuButton>
  )
}

function Description({ node }: { node: NodeJson }) {
  const { t, run } = useDesignKit()
  return (
    <div data-testid="design-design-description">
      <Separator />
      <div className="design-sublabels">
        <span>{t('Description')}</span>
      </div>
      <div className="design-d-description">
        <Textarea
          key={`${node.id}:${node.description ?? ''}`}
          size="2xs"
          className="design-text design-d-textarea"
          rows={3}
          defaultValue={node.description ?? ''}
          placeholder={t('Describe how and when to use this component')}
          aria-label={t('Description')}
          onKeyDown={(event) => event.stopPropagation()}
          onBlur={(event) => {
            const next = event.currentTarget.value.slice(0, 10000)
            if (next !== (node.description ?? '')) void run('node.set', { id: node.id, props: { description: next } })
          }}
          data-testid="design-design-description-field"
        />
      </div>
      <Space />
    </div>
  )
}

/** An icon button that opens a light menu. */
function IconMenu({ icon, label, items, menuWidth, testId }: { icon: IconComponent; label: string; items: MenuEntry[]; menuWidth?: number; testId?: string }) {
  const menu = useMenu()
  return (
    <span ref={menu.ref} className="design-d-anchor">
      <IconButton size="2xs" icon={icon} label={label} data-tip={label} onClick={menu.toggle} data-testid={testId} tooltip="none" />
      {menu.show(items, menuWidth, testId ? `${testId}-menu` : undefined)}
    </span>
  )
}

function InstanceBlock({ node, nested }: { node: NodeJson; nested: boolean }) {
  const { t, run } = useDesignKit()
  const inspect = useInspect()
  const tipFor = useShortcutTip()
  const answer = useQuery<PropsAnswer>('componentProperties', { id: node.id })
  const { all, swappable } = useLocalComponents()
  const id = node.id
  const main = node.mainComponent ?? null
  const missing = main === null || node.mainComponentName == null
  const setId = answer?.set ?? null
  const setEntry = setId !== null ? all.find((c) => c.id === setId) : undefined
  const name = setEntry?.name ?? node.mainComponentName ?? t('Main component deleted')
  const pageName = (page: number) => inspect.pages.find((p) => p.id === page)?.name ?? ''
  // The components by page (a heading over each page's), the one the instance is of checked.
  const isCurrent = (c: { id: number }) => c.id === setId || c.id === main
  const currentSwap = swappable.find(isCurrent)
  const swapOptions = swappable.map((c) => ({ value: String(c.id), label: c.name, buttonLabel: name, group: pageName(c.page), checked: isCurrent(c), testId: `design-design-swap-${c.name}` }))
  const more: MenuEntry[] = [
    ...(!missing ? [{ label: t('Go to main component'), onSelect: () => void run('component.goToMain', { id }) }, { label: t('Push changes to main component'), onSelect: () => void run('component.pushChanges', { id }) }] : []),
    ...(missing && !nested ? [{ label: t('Restore main component'), onSelect: () => void run('component.restoreMain', { id }) }] : []),
    { label: t('Reset all changes'), onSelect: () => void run('component.resetInstance', { ids: [id] }) },
    ...(!nested ? [{ label: t('Detach instance'), shortcut: tipFor('', 'component.detach').trim(), onSelect: () => void run('component.detach', { ids: [id] }) }] : []),
  ]
  const set = (properties: Record<string, unknown>) => void run('instance.setProperties', { ids: [id], properties })
  return (
    <div data-testid="design-design-instance">
      <Separator />
      <Heading title={nested ? t('Nested instance') : t('Instance')}>
        <IconButton size="2xs" icon={RotateCcwIcon} label={t('Reset all changes')} data-tip={t('Reset all changes')} onClick={() => void run('component.resetInstance', { ids: [id] })} data-testid="design-design-instance-reset" tooltip="none" />
        {!nested ? <IconButton size="2xs" icon={UnlinkIcon} label={t('Detach instance')} data-tip={tipFor(t('Detach instance'), 'component.detach')} onClick={() => void run('component.detach', { ids: [id] })} data-testid="design-design-instance-detach" tooltip="none" /> : null}
        <IconMenu icon={EllipsisIcon} label={t('More instance actions')} items={more} menuWidth={220} testId="design-design-instance-more" />
      </Heading>
      <Line>
        <span className="design-d-grow">
          <MenuSelect
            {...DROPDOWN}
            value={currentSwap ? String(currentSwap.id) : null}
            placeholder={name}
            options={swapOptions}
            icon={DiamondIcon}
            width="100%"
            menuWidth={200}
            maxHeight={420}
            label={t('Swap instance')}
            data={{ tip: t('Swap instance') }}
            onChange={(component) => {
              if (!swappable.some((c) => String(c.id) === component && isCurrent(c))) void run('instance.swap', { ids: [id], component: Number(component) })
            }}
            testId="design-design-instance-swap"
          />
        </span>
        {missing ? (
          <IconButton size="2xs" icon={ComponentIcon} label={t('Restore main component')} data-tip={t('Restore main component')} onClick={() => void run('component.restoreMain', { id })} tooltip="none" />
        ) : (
          <IconButton size="2xs" icon={ComponentIcon} label={t('Go to main component')} data-tip={t('Go to main component')} onClick={() => void run('component.goToMain', { id })} data-testid="design-design-go-to-main" tooltip="none" />
        )}
      </Line>
      {(answer?.properties ?? []).map((p) => (
        <Line key={p.name}>
          <span className="design-d-prop-label" data-tip={p.name}>
            <PropTypeIcon type={p.kind} size={12} />
            <span>{p.name}</span>
          </span>
          <span className="design-d-grow">
            {p.kind === 'variant' ? <MenuSelect {...DROPDOWN} checks={false} value={String(p.value ?? p.default ?? '')} placeholder={String(p.value ?? p.default ?? '')} options={(p.options ?? []).map((v) => ({ value: v, label: v }))} width="100%" label={p.name} onChange={(v) => set({ [p.name]: v })} testId={`design-design-instance-${p.name}`} /> : null}
            {p.kind === 'boolean' ? <Checkbox size="2xs" checked={(p.value ?? p.default) === true} aria-label={p.name} onChange={(on) => set({ [p.name]: on })} testId={`design-design-instance-${p.name}`} /> : null}
            {p.kind === 'text' ? <TextInput size="2xs" value={String(p.value ?? p.default ?? '')} width="100%" onCommit={(v) => set({ [p.name]: v })} data-testid={`design-design-instance-${p.name}`} mode="property" onDone={fieldDone} /> : null}
            {p.kind === 'instanceSwap' ? (
              <MenuSelect
                {...DROPDOWN}
                value={String(p.value ?? p.default)}
                placeholder={t('None')}
                options={[
                  // A preferred component is offered twice (under Preferred and All components): its first row's value is marked.
                  ...(p.preferred ?? []).map((c) => ({ value: `${PREFERRED}${c}`, label: all.find((x) => x.id === c)?.name ?? String(c), group: t('Preferred') })),
                  ...all.map((c) => ({ value: String(c.id), label: c.name, group: (p.preferred ?? []).length ? t('All components') : undefined })),
                ]}
                icon={DiamondIcon}
                width="100%"
                menuWidth={200}
                label={p.name}
                onChange={(value) => set({ [p.name]: Number(value.startsWith(PREFERRED) ? value.slice(PREFERRED.length) : value) })}
              />
            ) : null}
          </span>
        </Line>
      ))}
    </div>
  )
}

function SlotBlock({ node }: { node: NodeJson }) {
  const { t, run } = useDesignKit()
  const { all } = useLocalComponents()
  const label = (node.childCount ?? 0) === 0 ? t('Empty') : t('Default content')
  const slotMenu = useDropdownButton({ label, icon: SquareDashedPlusIcon, width: '100%', tip: t('Add content to this slot') })
  return (
    <div data-testid="design-design-slot">
      <Separator />
      <Heading title={t('Slot')} />
      <Line>
        <span className="design-d-prop-label">
          <SquareDashedPlusIcon size={12} />
          <span>{node.slot}</span>
        </span>
        <span className="design-d-grow">
          <MenuButton {...slotMenu.props} minWidth={200}>
            {menuRows([menuHeading(t('All components')), ...all.map((c) => ({ label: c.name, onSelect: () => void run('instance.slotInsert', { id: node.id, component: c.id }) })), { label: t('Select slot'), onSelect: () => void run('select.set', { ids: [node.id] }) }, { label: t('Reset slot'), onSelect: () => void run('instance.resetSlot', { id: node.id }) }])}
          </MenuButton>
        </span>
      </Line>
    </div>
  )
}

const OVERRIDE_LABELS: Record<string, string> = {
  fills: 'Fill',
  strokes: 'Stroke',
  effects: 'Effects',
  opacity: 'Opacity & blend',
  visible: 'Visibility',
  name: 'Layer name',
  corners: 'Corner radius',
  characters: 'Text content',
  textStyle: 'Text style',
  padding: 'Padding',
  gap: 'Gap',
  alignment: 'Alignment',
  grids: 'Layout grids',
  exports: 'Export settings',
  interactions: 'Interactions',
  modes: 'Variable modes',
  size: 'Size',
  resizing: 'Resizing',
  position: 'Position',
  component: 'Swapped instance',
  props: 'Instance properties',
  slot: 'Slot content',
}

function Overrides({ node }: { node: NodeJson }) {
  const { t, run } = useDesignKit()
  const groups = (node.overrides ?? []).filter((g) => g in OVERRIDE_LABELS)
  if (!groups.length) return null
  return (
    <div data-testid="design-design-overrides">
      <Separator />
      <Heading title={t('Overrides')}>
        <IconButton size="2xs" icon={RotateCcwIcon} label={t('Reset all overrides on this layer')} data-tip={t('Reset all overrides on this layer')} onClick={() => void run('component.resetOverride', { id: node.id })} data-testid="design-design-overrides-reset" tooltip="none" />
      </Heading>
      {groups.map((g) => (
        <Line key={g} h={26}>
          <span className="design-d-grow design-secondary">{t(OVERRIDE_LABELS[g])}</span>
          <IconButton size="3xs" icon={XIcon} label={t('Reset this override')} data-tip={t('Reset this override')} onClick={() => void run('component.resetOverride', { id: node.id, group: g })} data-testid={`design-design-override-${g}`} tooltip="none" />
        </Line>
      ))}
    </div>
  )
}

/** Binding a layer inside main component `owner` to one of its properties (`propRefs` says which one controls each field). */
function BindBlock({ node: n, owner }: { node: NodeJson; owner: number }) {
  const { t, run } = useDesignKit()
  const answer = useQuery<PropsAnswer>('componentProperties', { id: owner })
  const fields: Array<[string, string, string, IconComponent]> = [['visible', 'Visibility', 'boolean', EyeIcon]]
  if (n.type === 'TEXT') fields.push(['characters', 'Text', 'text', TypeIcon])
  if (n.type === 'INSTANCE') fields.push(['mainComponent', 'Instance', 'instanceSwap', DiamondIcon])
  if (n.type === 'FRAME') fields.push(['slot', 'Slot', 'slot', SquareDashedPlusIcon])
  const defs = answer?.properties ?? []
  return (
    <div data-testid="design-design-bind">
      <Separator />
      <Heading title={t('Component property')} />
      {fields.map(([field, label, type, Glyph]) => {
        const matching = defs.filter((d) => d.kind === type)
        const bound = n.propRefs?.[field] ?? (field === 'slot' && n.slot ? n.slot : null)
        const name = Array.from({ length: defs.length + 2 }, (_, k) => (k === 0 ? label : `${label} ${k + 1}`)).find((x) => !defs.some((d) => d.name === x)) ?? label
        const items: MenuEntry[] = [
          ...matching.map((d) => ({ label: d.name, onSelect: () => void run('component.bindProperty', { layer: n.id, property: d.name, field }) })),
          ...(type === 'slot'
            ? bound
              ? [{ label: t('Remove slot'), onSelect: () => void run('component.removeSlot', { id: n.id }) }]
              : [{ label: t('Make slot'), onSelect: () => void run('component.makeSlot', { id: n.id }) }]
            : [{ label: t('Create property…'), onSelect: () => void run('component.addProperty', { id: n.id, name, kind: type }) }, { label: t('Detach property'), onSelect: () => void run('component.bindProperty', { layer: n.id, property: null, field }) }]),
        ]
        return (
          <Line key={field}>
            <Glyph size={14} className={bound ? 'design-d-component-icon' : 'design-d-icon-secondary'} />
            {/* The label and the dropdown sit left to right, 8 apart. */}
            <span className="design-secondary">{t(label)}</span>
            <BindMenu label={bound ?? t('Not bound')} items={items} testId={`design-design-bind-${field}`} />
          </Line>
        )
      })}
    </div>
  )
}
