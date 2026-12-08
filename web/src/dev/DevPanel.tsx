/**
 * Dev Mode's Inspect panel (2.6, upstream `panels/right/inspect.rs` and `panels/dev_mode.rs`).
 * Nothing selected: the ready-for-dev list, the annotation categories and the page's kept
 * measurements. A layer selected: its status (Focus view, Compare changes), annotations, dev
 * resources, measurements, inspected properties in a colour format, assets, the component
 * playground, code and Connect to code.
 */
import { useEffect, useMemo, useRef, useState } from 'react'
import { CheckIcon, CodeXmlIcon, FrameIcon, LinkIcon, MessageSquareIcon, MinusIcon, PencilIcon, PlusIcon, RotateCwIcon, RulerIcon, UploadIcon } from '@kition/tessera/icons/react'
import { useDesignKit, useQuery, useSelection } from '../kit/hooks'
import { Button, Checkbox, ColorGrid, IconButton, TextInput, toast, AnchoredPanel, MenuButton, MenuSelect, SwatchButton } from '@kition/tessera/ui'
import { DROPDOWN, menuRows, useDropdownButton, Note, Row, SectionHeader, Separator, SubLabels, type MenuEntry } from '../ui'
import { loadCheckpoint, useCheckpoints } from './checkpoints'
import { COLOR_FORMATS, LANGUAGES, STATUS_COLORS, copyText, setDev, useDev, type CodeLanguage, type ColorFormat, type FocusState, type ReadyFilter } from './store'
import { NoteField, PropList, TwoLineRow, toBytes, useThumbnail, type Prop } from './widgets'
import './dev.css'
import { fieldDone, KeyboardReturn } from '../kit/focus'
import { exportBeside } from '../design/exportFiles'
import { BLACK, colorJson, fromHex, readColor, toCssHex } from '../paint/color'

/** An answered colour object as the CSS the panel draws (`#RRGGBB`). */
const cssOf = (v: unknown) => toCssHex(readColor(v) ?? BLACK)
const withCss = (c: Category) => ({ ...c, color: cssOf(c.color) })

export type Section = { title: string; rows: Prop[] }
type Category = { id: string; name: string; color: string; count: number }
type Annotation = { id: number; index: number; label: string; name: string; category: { id: string; name: string; color: string } | null; properties: Array<Prop & { property: string }> }
type Redline = { from: number; fromName: string; index: number; to?: number | null; toName?: string | null; side?: string | null; labels: string[] }
type SelectionNode = { id: number; name: string; type: string; devStatus?: string; devChanged?: boolean }
type LayerRow = { id: number; type: string; children?: LayerRow[] }

/** The pinnable properties (engine `annotations::PINNABLE`): id, label, inspected section, row label. */
const PINNABLE: Array<[string, string, string, string | null]> = [
  ['width', 'Width', 'Layout', 'Width'],
  ['height', 'Height', 'Layout', 'Height'],
  ['top', 'Top', 'Layout', 'Top'],
  ['left', 'Left', 'Layout', 'Left'],
  ['rotation', 'Rotation', 'Layout', 'Rotation'],
  ['opacity', 'Opacity', 'Layout', 'Opacity'],
  ['cornerRadius', 'Corner radius', 'Layout', 'Radius'],
  ['direction', 'Direction', 'Auto layout', 'Direction'],
  ['gap', 'Gap', 'Auto layout', 'Gap'],
  ['padding', 'Padding', 'Auto layout', 'Padding'],
  ['alignment', 'Alignment', 'Auto layout', 'Align'],
  ['fontFamily', 'Font', 'Typography', 'Font'],
  ['fontStyle', 'Font style', 'Typography', 'Style'],
  ['fontSize', 'Font size', 'Typography', 'Size'],
  ['lineHeight', 'Line height', 'Typography', 'Line height'],
  ['letterSpacing', 'Letter spacing', 'Typography', 'Letter spacing'],
  ['textAlign', 'Text align', 'Typography', 'Align'],
  ['fill', 'Fill', 'Fills', null],
  ['stroke', 'Stroke', 'Strokes', null],
  ['strokeWeight', 'Stroke weight', 'Strokes', 'Weight'],
  ['effects', 'Effects', 'Effects', null],
]

/** Whether the inspected `sections` have something for pinnable `p` (`annotations::applies`). */
/**
 * Text wrapped at spaces first: a row breaks at its last space when it has one, and only falls
 * back to a dash (or any character) inside a word too long for a row. Browsers take the last break
 * of any kind, so words with a dash are kept whole unless they cannot fit (`.design-dash-word`).
 */
function spaceWrapped(text: string) {
  return text.split(/(\s+)/).map((part, i) => (part.includes('-') && !/\s/.test(part) ? <span key={i} className="design-dash-word">{part}</span> : part))
}

function applies(sections: Section[], [, , section, row]: (typeof PINNABLE)[number]) {
  const s = sections.find((item) => item.title === section)
  if (!s) return false
  if (row) return s.rows.some((r) => r.label === row)
  return s.rows.some((r) => !PINNABLE.some(([, , other, label]) => other === section && label === r.label))
}

export const CATEGORY_COLORS = ['#2F6FEB', '#8A4FE0', '#1E9E6A', '#D97A06', '#D63A3A', '#D13F9B', '#1192A8', '#6B7280']
const MAX_ANNOTATIONS = 64
const MAX_RESOURCES = 32

/** The status colour of a frame (`canvas::status_label`): ready, changed, completed; else none. */
export function statusColor(status: string | undefined, changed: boolean | undefined): string | null {
  if (status === 'readyForDev') return changed ? STATUS_COLORS.changed : STATUS_COLORS.readyForDev
  if (status === 'completed') return STATUS_COLORS.completed
  return null
}

export function DevPanel() {
  const selection = useSelection()
  return (
    <div className="design-dev" data-testid="design-dev-panel">
      {selection.count ? <LayerInspect ids={selection.ids} /> : <NothingSelected />}
    </div>
  )
}

// ------------------------------------------------------------------ nothing selected

function NothingSelected() {
  const { t } = useDesignKit()
  return (
    <>
      <SectionHeader title={t('Inspect')} />
      <Note>{t('Select a layer to see its properties and code')}</Note>
      <Note>{t('Hover other layers to measure the distance')}</Note>
      <ReadyList />
      <Categories />
      <Measurements ids={[]} parentOf={null} />
    </>
  )
}

const FILTERS: Array<{ value: ReadyFilter; label: string }> = [
  { value: 'readyForDev', label: 'Ready for dev' },
  { value: 'changed', label: 'Changed' },
  { value: 'completed', label: 'Completed' },
  { value: 'any', label: 'Any status' },
]

function ReadyList() {
  const { t, run, viewTo, inspect } = useDesignKit()
  const dev = useDev()
  const status = dev.readyFilter === 'changed' ? 'readyForDev' : dev.readyFilter
  const answer = useQuery<{ items: Array<{ id: number; name: string; page: number; status: string; changed: boolean }> }>('readyForDev', { status })
  const items = (answer?.items ?? []).filter((item) => dev.readyFilter !== 'changed' || item.changed)
  const filter = FILTERS.find((item) => item.value === dev.readyFilter) ?? FILTERS[0]
  return (
    <>
      <Separator />
      <SectionHeader title={t('Ready for dev')} dim={items.length === 0} />
      <Row>
        <MenuSelect<ReadyFilter> {...DROPDOWN} offset={4} value={filter.value} options={FILTERS.map((item) => ({ value: item.value, label: t(item.label) }))} icon={CodeXmlIcon} width="100%" label={t('Ready for dev')} testId="design-dev-ready-filter" onChange={(readyFilter) => setDev({ readyFilter })} />
      </Row>
      {items.length === 0 ? (
        <Note>{t('Nothing here yet. Set a frame\'s status to list it.')}</Note>
      ) : (
        <div className="design-dev-list">
          {items.map((item) => (
            <div
              key={item.id}
              className="design-dev-ready"
              role="button"
              data-tip={t('Go to {name}', { name: item.name })}
              data-testid={`design-dev-ready-${item.id}`}
              onClick={async () => {
                await run('select.set', { ids: [item.id] })
                await viewTo('view.zoomSelection')
              }}
            >
              <span className="design-dev-dot" style={{ background: statusColor(item.status, item.changed) ?? 'var(--design-text-tertiary)' }} />
              <span className="design-dev-ready-name">{item.name}</span>
              {item.changed ? <span className="design-dev-badge" style={{ background: STATUS_COLORS.changed }}>{t('Changed')}</span> : null}
              <span className="design-dev-ready-page">{inspect.pages.find((page) => page.id === item.page)?.name ?? ''}</span>
              <span className="design-dev-ready-focus" onClick={(event) => event.stopPropagation()}>
                <IconButton size="2xs" variant="subtle" icon={FrameIcon} label={t('Open in focus view')} data-tip={t('Open in focus view')} onClick={() => void focusOn(run, item.id)} data-testid={`design-dev-ready-focus-${item.id}`} tooltip="none" />
              </span>
            </div>
          ))}
        </div>
      )}
    </>
  )
}

/** Runs `dev.focus` (the focus bar follows `dev.focusState`). */
export async function focusOn(run: ReturnType<typeof useDesignKit>['run'], id: number | null, direction?: 'next' | 'previous') {
  await run('dev.focus', direction ? { direction } : { id })
}

function Categories() {
  const { t, run } = useDesignKit()
  const dev = useDev()
  const answer = useQuery<{ categories: Category[] }>('annotationCategories')
  const categories = (answer?.categories ?? []).map(withCss)
  const only = categories.find((c) => c.id === dev.categories)
  const add = () => {
    let k = 1
    while (categories.some((c) => c.name.toLowerCase() === `category ${k}`)) k += 1
    void run('annotation.addCategory', { name: `Category ${k}` })
  }
  return (
    <>
      <Separator />
      <SectionHeader title={t('Annotations')} actions={[{ icon: PlusIcon, label: t('Add a category'), onClick: add, testId: 'design-dev-add-category' }]} />
      <Row>
        <MenuSelect
          {...DROPDOWN}
          offset={4}
          value={dev.categories === 'all' || dev.categories === 'none' || only ? dev.categories : 'all'}
          options={[{ value: 'all', label: t('All categories') }, { value: 'none', label: t('No category') }, ...categories.map((c) => ({ value: c.id, label: c.name, color: c.color }))]}
          icon={only ? undefined : MessageSquareIcon}
          width="100%"
          label={t('Annotations shown on the canvas')}
          data={{ tip: t('Annotations shown on the canvas') }}
          testId="design-dev-category-filter"
          onChange={(categories) => setDev({ categories })}
        />
      </Row>
      <SubLabels labels={[t('Categories')]} />
      {categories.map((c) => (
        <CategoryRow key={c.id} category={c} />
      ))}
      <div style={{ height: 4 }} />
    </>
  )
}

function CategoryRow({ category }: { category: Category }) {
  const { t, run } = useDesignKit()
  const swatch = useRef<HTMLButtonElement>(null)
  const [open, setOpen] = useState(false)
  return (
    <div className="design-dev-category" data-testid={`design-dev-category-${category.id}`}>
      <SwatchButton ref={swatch} size="4xs" className="design-dev-category-swatch" color={category.color} aria-label={t('Colour')} aria-expanded={open} data-tip={t('Colour')} onClick={() => setOpen((now) => !now)} />
      {open ? (
        <AnchoredPanel open anchor={swatch.current} onClose={() => setOpen(false)} ownKeys className="design-popover design-dev-palette">
          <KeyboardReturn />
          <ColorGrid
            colors={CATEGORY_COLORS}
            columns={CATEGORY_COLORS.length}
            swatchSize={18}
            selected={category.color}
            onPick={(color) => {
              setOpen(false)
              void run('annotation.editCategory', { id: category.id, color: colorJson(fromHex(color) ?? BLACK) })
            }}
            testId={`design-dev-category-${category.id}-palette`}
          />
        </AnchoredPanel>
      ) : null}
      <TextInput
        size="2xs"
        mode="property"
        className="design-dev-inline"
        value={category.name}
        aria-label={t('Name')}
        onKeyDown={(event) => event.stopPropagation()}
        onCommit={(text) => {
          const name = text.trim()
          if (name && name !== category.name) void run('annotation.editCategory', { id: category.id, name })
        }}
        onDone={fieldDone}
      />
      <IconButton size="2xs" icon={MinusIcon} label={t('Delete category (its annotations stay)')} data-tip={t('Delete category (its annotations stay)')} onClick={() => void run('annotation.removeCategory', { id: category.id })} data-testid={`design-dev-category-remove-${category.id}`} tooltip="none" />
    </div>
  )
}

const SIDES = [
  ['top', 'Along the top'],
  ['right', 'Along the right'],
  ['bottom', 'Along the bottom'],
  ['left', 'Along the left'],
] as const

/** Kept measurements: with `ids`, those touching the first, and the "Add measurement" menu. */
function Measurements({ ids, parentOf }: { ids: number[]; parentOf: Map<number, number | null> | null }) {
  const { t, run } = useDesignKit()
  const all = useQuery<Redline[]>('redlines', {})
  const first = ids[0] ?? null
  const rows = (all ?? []).filter((m) => first == null || m.from === first || m.to === first)
  if (first == null && rows.length === 0) return null
  const side = (s: string | null | undefined) => t(SIDES.find(([key]) => key === s)?.[1] ?? 'Along the left')
  const around = first != null && parentOf?.get(first) != null
  return (
    <>
      <Separator />
      <SectionHeader title={t('Measurements')} dim={rows.length === 0} />
      {rows.map((m) => (
        <TwoLineRow
          key={`${m.from}:${m.index}`}
          icon={RulerIcon}
          title={m.to != null ? `${m.fromName} → ${m.toName ?? ''}` : `${m.fromName} · ${side(m.side)}`}
          sub={m.labels.join(' · ')}
          onClick={() => void run('select.set', { ids: [m.from] })}
          reserve={37}
          testId={`design-dev-measurement-${m.from}-${m.index}`}
        >
          <IconButton size="2xs" icon={MinusIcon} label={t('Remove measurement')} data-tip={t('Remove measurement')} onClick={() => void run('devMode.removeMeasurement', { from: m.from, index: m.index })} data-testid={`design-dev-measurement-remove-${m.from}-${m.index}`} tooltip="none" />
        </TwoLineRow>
      ))}
      {first != null ? (
        <Row>
          <AddMeasurement ids={ids} first={first} around={around} />
        </Row>
      ) : null}
      <div style={{ height: 4 }} />
    </>
  )
}

// ------------------------------------------------------------------ a layer selected

/** Parents and types from the layers tree (the selection's ancestors are always listed). */
/** Add measurement: between the selected layers, to the layer around it, or along a side. */
function AddMeasurement({ ids, first, around }: { ids: number[]; first: number; around: boolean }) {
  const { t, run } = useDesignKit()
  const menu = useDropdownButton({ label: t('Add measurement'), icon: RulerIcon, width: '100%', offset: 4, tip: t('Keep a measurement on the canvas for developers'), testId: 'design-dev-add-measurement' })
  const items = (): MenuEntry[] => {
    const items: MenuEntry[] = []
    if (ids.length >= 2) items.push({ label: t('Between the selected layers'), onSelect: () => void run('devMode.addMeasurement', { from: ids[0], to: ids[1] }) })
    if (around) items.push({ label: t('To the layer around it'), onSelect: () => void run('devMode.addMeasurement', { from: first }) })
    for (const [key, label] of SIDES) items.push({ label: t(label), onSelect: () => void run('devMode.addMeasurement', { from: first, side: key }), testId: `design-dev-add-measurement-${key}` })
    return items
  }
  return <MenuButton {...menu.props}>{menu.open ? menuRows(items()) : null}</MenuButton>
}

function useTree() {
  const layers = useQuery<{ page: number; rows: LayerRow[] }>('layers')
  return useMemo(() => {
    const parentOf = new Map<number, number | null>()
    const typeOf = new Map<number, string>()
    const walk = (rows: LayerRow[], parent: number | null) => {
      for (const row of rows) {
        parentOf.set(row.id, parent)
        typeOf.set(row.id, row.type)
        if (row.children) walk(row.children, row.id)
      }
    }
    walk(layers?.rows ?? [], null)
    return { parentOf, typeOf }
  }, [layers])
}

const FRAME_LIKE = new Set(['FRAME', 'COMPONENT', 'COMPONENT_SET'])

function LayerInspect({ ids }: { ids: number[] }) {
  const { t } = useDesignKit()
  const dev = useDev()
  const first = ids[0]
  // `ids` (the inspected selection) change at once; the `selection` query keeps its last answer
  // until the engine answers the new revision, so right after a selection change it still lists the
  // previous layers. Its nodes count only once it answers for these ids.
  const selection = useQuery<{ ids: number[]; nodes: SelectionNode[] }>('selection')
  const current = selection != null && selection.ids.length === ids.length && ids.every((id) => selection.ids.includes(id))
  const nodes = current ? selection.nodes : []
  const node = nodes.find((n) => n.id === first)
  const tree = useTree()
  const hasStatus = (id: number) => {
    const type = tree.typeOf.get(id)
    if (type === 'SECTION') return true
    if (!type || !FRAME_LIKE.has(type)) return false
    const parent = tree.parentOf.get(id)
    return parent == null || tree.typeOf.get(parent) === 'SECTION'
  }
  const statusShown = nodes.length > 0 && ids.every((id) => tree.typeOf.has(id) && hasStatus(id))
  const props = useQuery<{ sections: Section[] }>('devInspect', { id: first, colorFormat: dev.colorFormat })
  const sections = props?.sections ?? []
  const color = COLOR_FORMATS.find((item) => item.value === dev.colorFormat) ?? COLOR_FORMATS[0]
  const insideInstance = useMemo(() => {
    for (let at = tree.parentOf.get(first); at != null; at = tree.parentOf.get(at)) if (tree.typeOf.get(at) === 'INSTANCE') return true
    return false
  }, [first, tree])
  return (
    <>
      <SectionHeader title={node?.name ?? ''} testId="design-dev-layer-header" />
      {statusShown ? <Status nodes={nodes} /> : null}
      <Annotations id={first} sections={sections} />
      <DevResources id={first} insideInstance={insideInstance} nodes={nodes} />
      <Measurements ids={ids} parentOf={tree.parentOf} />
      <Row>
        <span className="design-dev-label">{t('Color format')}</span>
        <MenuSelect<ColorFormat> {...DROPDOWN} offset={4} checks={false} value={color.value} options={COLOR_FORMATS.map((item) => ({ value: item.value, label: item.label }))} width={72} label={t('Color format')} testId="design-dev-color-format" onChange={(colorFormat) => setDev({ colorFormat })} />
      </Row>
      <InspectSections sections={sections} />
      <Assets ids={ids} />
      <CodeSections id={first} type={tree.typeOf.get(first) ?? node?.type ?? ''} />
    </>
  )
}

/** The inspected properties' sections (upstream `inspect_section`), as the Inspect tab and the presenter show them. */
export function InspectSections({ sections, testId = 'design-dev-section' }: { sections: Section[]; testId?: string }) {
  const { t } = useDesignKit()
  return (
    <>
      {sections.map((section) => (
        <div key={section.title} data-testid={`${testId}-${section.title.replace(/\W+/g, '-').toLowerCase()}`}>
          <Separator />
          <div className="design-dev-section-title">{t(section.title)}</div>
          <PropList label={t(section.title)} props={section.rows} />
          <div style={{ height: 4 }} />
        </div>
      ))}
    </>
  )
}

function Status({ nodes }: { nodes: SelectionNode[] }) {
  const { t, run } = useDesignKit()
  const focused = useQuery<FocusState | null>('dev.focusState')
  const designKit = useDesignKit()
  // The newest saved version (the host's checkpoints).
  const newestVersion = useCheckpoints(true).list[0] ?? null
  const key = (n: SelectionNode) => `${n.devStatus ?? 'none'}:${n.devStatus === 'readyForDev' && n.devChanged ? 1 : 0}`
  const same = nodes.every((n) => key(n) === key(nodes[0]))
  const one = nodes[0]
  const label = !same ? t('Mixed') : one.devStatus === 'readyForDev' ? t(one.devChanged ? 'Changed' : 'Ready for dev') : one.devStatus === 'completed' ? t('Completed') : t('No status')
  const ids = nodes.map((n) => n.id)
  const single = nodes.length === 1 ? one : null
  const changed = single?.devStatus === 'readyForDev' && single.devChanged === true
  const newest = !changed ? newestVersion : null
  const statusMenu = useDropdownButton({ label, mixed: !same, icon: CodeXmlIcon, width: '100%', offset: 4, ariaLabel: t('Status'), escapeToButton: true, testId: 'design-dev-status' })
  return (
    <>
      <Separator />
      <SubLabels labels={[t('Status')]} />
      <Row>
        <MenuButton {...statusMenu.props}>
          {statusMenu.open
            ? menuRows(
                [
                  ['none', 'No status'],
                  ['readyForDev', 'Ready for dev'],
                  ['completed', 'Completed'],
                ].map(([value, text]) => ({ label: t(text), onSelect: () => void run('node.set', { ids, props: { devStatus: value } }), testId: `design-dev-status-${value}` })),
              )
            : null}
        </MenuButton>
      </Row>
      {single ? (
        <Row>
          {focused?.id !== single.id ? (
            <Button size="2xs" data-tip={t('Show only this on the canvas')} onClick={() => void focusOn(run, single.id)} data-testid="design-dev-focus-view">
              {t('Focus view')}
            </Button>
          ) : null}
          {changed || newest ? (
            <Button
              size="2xs"
              variant={changed ? 'primary' : 'secondary'}
              data-tip={t(changed ? 'What changed since it was marked ready for dev' : 'What changed since a saved version')}
              onClick={async () => {
                const snapshot = newest ? await loadCheckpoint(designKit, newest.id).then((v) => v.snapshot, () => null) : null
                if (newest && !snapshot) return
                void run('dev.compare', { id: single.id, snapshot, show: true })
              }}
              data-testid="design-dev-compare"
            >
              {t('Compare changes')}
            </Button>
          ) : null}
        </Row>
      ) : null}
      <div style={{ height: 4 }} />
    </>
  )
}

function Annotations({ id, sections }: { id: number; sections: Section[] }) {
  const { t, run } = useDesignKit()
  const answer = useQuery<{ annotations: Annotation[] }>('annotations', { id })
  const categories = (useQuery<{ categories: Category[] }>('annotationCategories')?.categories ?? []).map(withCss)
  const list = (answer?.annotations ?? [])
    .filter((a) => a.id === id)
    .map((a) => ({ ...a, category: a.category ? withCss(a.category as Category) : null, properties: a.properties.map((p) => (p.color ? { ...p, color: cssOf(p.color) } : p)) }))
  return (
    <>
      <Separator />
      <SectionHeader title={t('Annotations')} dim={list.length === 0} />
      {list.map((a) => {
        const pinned = a.properties.map((p) => p.property)
        return (
          <div key={a.index} className="design-dev-annotation" data-testid={`design-dev-annotation-${a.index}`}>
            <div className="design-dev-note-head">
              <span>{t('Note {n}', { n: a.index + 1 })}</span>
              <IconButton size="2xs" icon={MinusIcon} label={t('Remove annotation')} data-tip={t('Remove annotation')} onClick={() => void run('annotation.remove', { id, index: a.index })} data-testid={`design-dev-annotation-remove-${a.index}`} tooltip="none" />
            </div>
            <Row height={30}>
              <MenuSelect
                {...DROPDOWN}
                offset={4}
                value={a.category?.id ?? ''}
                options={[{ value: '', label: t('No category') }, ...categories.map((c) => ({ value: c.id, label: c.name, color: c.color }))]}
                width="100%"
                label={t('Category')}
                testId={`design-dev-annotation-category-${a.index}`}
                onChange={(category) => void run('annotation.edit', { id, index: a.index, category: category === '' ? null : category })}
              />
            </Row>
            <NoteField
              value={a.label}
              rows={2}
              placeholder={t('Add a note for developers')}
              testId={`design-dev-annotation-note-${a.index}`}
              onCommit={(label) => {
                if (!label.trim() && a.properties.length === 0) void run('annotation.remove', { id, index: a.index })
                else void run('annotation.edit', { id, index: a.index, label })
              }}
            />
            <div style={{ height: 2 }} />
            {a.properties.length ? <PropList label={t('Properties')} props={a.properties.map((p) => ({ ...p, value: p.value || '—' }))} /> : null}
            <Row height={30}>
              <PinMenu
                index={a.index}
                rows={PINNABLE.filter((p) => pinned.includes(p[0]) || applies(sections, p))}
                pinned={pinned}
                onPin={(next) => {
                  if (!next.length && !a.label.trim()) void run('annotation.remove', { id, index: a.index })
                  else void run('annotation.edit', { id, index: a.index, properties: next })
                }}
              />
            </Row>
            <div style={{ height: 6 }} />
          </div>
        )
      })}
      {list.length < MAX_ANNOTATIONS ? (
        <NoteField
          key={`new:${id}:${list.length}`}
          value=""
          rows={1}
          clearOnCommit
          placeholder={t('Add an annotation for developers')}
          testId="design-dev-annotation-new"
          onCommit={(label) => {
            if (label.trim()) void run('annotation.add', { id, label })
          }}
        />
      ) : null}
      <div style={{ height: 4 }} />
    </>
  )
}

/** An annotation's Pin a property: a check list of the properties it shows. */
function PinMenu({ index, rows, pinned, onPin }: { index: number; rows: (typeof PINNABLE)[number][]; pinned: string[]; onPin: (next: string[]) => void }) {
  const { t } = useDesignKit()
  const menu = useDropdownButton({ label: t('Pin a property'), icon: PlusIcon, width: '100%', offset: 4, testId: `design-dev-annotation-pin-${index}` })
  return (
    <MenuButton {...menu.props}>
      {menu.open
        ? menuRows(
            rows.map((p) => ({
              label: t(p[1]),
              checked: pinned.includes(p[0]),
              testId: `design-dev-pin-${p[0]}`,
              onSelect: () => onPin(pinned.includes(p[0]) ? pinned.filter((q) => q !== p[0]) : [...pinned, p[0]]),
            })),
          )
        : null}
    </MenuButton>
  )
}

function DevResources({ id, insideInstance, nodes }: { id: number; insideInstance: boolean; nodes: SelectionNode[] }) {
  const { t, run } = useDesignKit()
  const list = useQuery<Array<{ name: string; url: string; index?: number; from?: number }>>('devResources', { id }) ?? []
  const own = list.filter((item) => item.index != null).length
  const canAdd = !insideInstance && own < MAX_RESOURCES
  const [adding, setAdding] = useState(false)
  const [editing, setEditing] = useState<number | null>(null)
  const fromName = (from: number) => nodes.find((n) => n.id === from)?.name
  const open = (url: string) => {
    if (/^https?:\/\//i.test(url)) window.open(url, '_blank', 'noopener')
  }
  return (
    <>
      <Separator />
      <SectionHeader title={t('Dev resources')} dim={list.length === 0 && !adding} actions={canAdd ? [{ icon: PlusIcon, label: t('Add dev resource'), onClick: () => setAdding((now) => !now), testId: 'design-dev-add-resource' }] : []} />
      {list.map((item, k) =>
        item.index != null && editing === item.index ? (
          <div key={k}>
            <SubLabels labels={[t('Name'), t('Link')]} />
            <Row>
              <TextInput size="2xs" value={item.name} placeholder={t('Name')} width="calc(50% - 20px)" onCommit={(name) => void run('devResource.edit', { id, index: item.index, name })} aria-label={t('Name')} mode="property" onDone={fieldDone} />
              <TextInput size="2xs" value={item.url} placeholder="https://…" width="calc(50% - 20px)" onCommit={(url) => void run('devResource.edit', { id, index: item.index, url })} aria-label="https://…" mode="property" onDone={fieldDone} />
              <IconButton size="2xs" icon={CheckIcon} label={t('Done')} data-tip={t('Done')} onClick={() => setEditing(null)} tooltip="none" />
            </Row>
          </div>
        ) : (
          <TwoLineRow key={k} icon={LinkIcon} title={item.name} accent sub={item.from != null ? t('From {name}', { name: fromName(item.from) ?? '' }) : item.url} tip={item.url} onClick={() => open(item.url)} reserve={item.index != null ? 68 : 16} testId={`design-dev-resource-${k}`}>
            {item.index != null ? (
              <>
                <IconButton size="2xs" icon={PencilIcon} label={t('Edit dev resource')} data-tip={t('Edit dev resource')} onClick={() => setEditing(item.index ?? null)} tooltip="none" />
                <IconButton
                  size="2xs"
                  icon={MinusIcon}
                  label={t('Remove dev resource')}
                  data-tip={t('Remove dev resource')}
                  onClick={() => {
                    setEditing(null)
                    void run('devResource.remove', { id, index: item.index })
                  }}
                  data-testid={`design-dev-resource-remove-${k}`}
                  tooltip="none"
                />
              </>
            ) : null}
          </TwoLineRow>
        ),
      )}
      {adding && canAdd ? (
        <Row>
          <TextInput
            size="2xs"
            value=""
            autoFocus
            width="100%"
            placeholder={t('Paste a link (https://…)')}
            data-testid="design-dev-resource-new"
            onCommit={async (url) => {
              if (url.trim() && (await run('devResource.add', { id, url: url.trim() })) != null) setAdding(false)
            }}
            aria-label={t('Paste a link (https://…)')}
            mode="property"
            onDone={fieldDone}
          />
        </Row>
      ) : list.length === 0 && canAdd ? (
        <Note>{t('Link docs, code or tickets for developers.')}</Note>
      ) : null}
      <div style={{ height: 4 }} />
    </>
  )
}

const FORMATS = ['PNG', 'JPG', 'SVG', 'PDF', 'WebP', 'XML'] as const
type Format = (typeof FORMATS)[number]

function Assets({ ids }: { ids: number[] }) {
  const { t, editor } = useDesignKit()
  const answer = useQuery<{ assets: Array<{ id: number; name: string; kind: string; exports: string[] }> }>('devAssets', { ids })
  const assets = answer?.assets ?? []
  return (
    <>
      <Separator />
      <SectionHeader title={t('Assets')} actions={assets.length ? [{ icon: UploadIcon, label: t('Export all'), onClick: () => void exportBeside(editor, { ids: assets.map((a) => a.id), perObject: true, assets: true }), testId: 'design-dev-export-all' }] : []} />
      {assets.length === 0 ? <Note>{t('No assets: no export settings, icons or images. Add export settings in the Design tab.')}</Note> : assets.map((asset) => <AssetRow key={asset.id} asset={asset} />)}
      <div style={{ height: 4 }} />
    </>
  )
}

const formats = new Map<number, (typeof FORMATS)[number]>()

function AssetRow({ asset }: { asset: { id: number; name: string; exports: string[] } }) {
  const { t, editor } = useDesignKit()
  const thumb = useThumbnail(asset.id, 40)
  const initial = FORMATS.find((f) => asset.exports[0]?.toUpperCase().startsWith(f.toUpperCase())) ?? 'PNG'
  const [format, setFormat] = useState<(typeof FORMATS)[number]>(formats.get(asset.id) ?? initial)
  const exportIt = async () => {
    const ext = format === 'XML' ? 'xml' : format.toLowerCase()
    // One asset in the chosen format, through the one export command (KitCommon CM-F).
    await exportBeside(editor, { format: ext, ids: [asset.id] }, asset.name.split('/').pop() ?? asset.name)
  }
  return (
    <div className="design-dev-asset" role="button" data-tip={t('Export {name}', { name: asset.name })} data-testid={`design-dev-asset-${asset.id}`} onClick={() => void exportIt()}>
      <span className="design-dev-asset-thumb">{thumb ? <img src={thumb} alt="" /> : null}</span>
      <span className="design-dev-asset-name">{asset.name}</span>
      <span className="design-dev-asset-format" onClick={(event) => event.stopPropagation()}>
        <MenuSelect<Format>
          {...DROPDOWN}
          offset={4}
          checks={false}
          value={format}
          options={FORMATS.map((f) => ({ value: f, label: f }))}
          width={74}
          label={t('Format')}
          onChange={(f) => {
            formats.set(asset.id, f)
            setFormat(f)
          }}
        />
      </span>
      <span className="design-dev-asset-export">
        <UploadIcon size={12} />
      </span>
    </div>
  )
}

type Playground = { code: string; component: number; set?: number | null; properties: Array<{ name: string; kind: string; value: unknown; options?: string[] }> }

const COMPONENTISH = new Set(['COMPONENT', 'COMPONENT_SET', 'INSTANCE'])

function CodeSections({ id, type }: { id: number; type: string }) {
  const { t } = useDesignKit()
  const dev = useDev()
  const language = LANGUAGES.find((l) => l.value === dev.language) ?? LANGUAGES[0]
  const [tried, setTried] = useState<{ id: number; values: Record<string, unknown> }>({ id, values: {} })
  const values = tried.id === id ? tried.values : {}
  const isComponent = COMPONENTISH.has(type)
  const playground = useQuery<Playground>('playground', { id, properties: values, language: dev.language === 'tailwind' ? 'react' : dev.language }, { skip: !isComponent })
  const code = useQuery<{ code: string; connected: boolean }>('code', { id, language: dev.language, unit: language.web && dev.rem ? 'rem' : 'px' })
  const triedAny = Object.keys(values).length > 0
  const shown = triedAny && playground ? playground.code : (code?.code ?? '')
  const copy = () => {
    void copyText(shown)
    toast.info(t('Copied {value}', { value: language.label }))
  }
  return (
    <>
      {isComponent && playground ? <PlaygroundSection id={id} playground={playground} values={values} onValues={(next) => setTried({ id, values: next })} /> : null}
      <Separator />
      <SectionHeader title={t('Code')} actions={[{ icon: UploadIcon, label: t('Copy'), onClick: copy }]} />
      <Row>
        <MenuSelect<CodeLanguage> {...DROPDOWN} offset={4} checks={false} value={language.value} options={LANGUAGES.map((l) => ({ value: l.value, label: l.label }))} icon={CodeXmlIcon} width={120} label={t('Code')} testId="design-dev-language" onChange={(value) => setDev({ language: value })} />
        {language.web ? <MenuSelect {...DROPDOWN} offset={4} checks={false} value={dev.rem ? 'rem' : 'px'} options={[{ value: 'px', label: 'px' }, { value: 'rem', label: 'rem' }]} width={56} label={t('Unit')} testId="design-dev-unit" onChange={(unit) => setDev({ rem: unit === 'rem' })} /> : null}
      </Row>
      {/* A trailing line break shows as an empty last line; a <pre> does not show it by itself. */}
      <pre className="design-dev-code" data-testid="design-dev-code">
        {spaceWrapped(shown.endsWith('\n') ? `${shown}\n` : shown)}
      </pre>
      <Row>
        {/* A plain button: no frame until hovered. */}
        <Button variant="ghost" size="2xs" onClick={copy} data-testid="design-dev-copy-code">
          {t('Copy {value}', { value: language.label })}
        </Button>
      </Row>
      {isComponent && playground ? <ConnectSection id={id} owner={playground.set ?? playground.component} connected={code?.connected === true} /> : null}
    </>
  )
}

/** The playground's instance with the tried values (`playgroundPreview`, drawn on a copy) as an object URL. */
function usePlaygroundPreview(id: number, values: Record<string, unknown>, side: number): string | null {
  const { invoke, revision } = useDesignKit()
  const [url, setUrl] = useState<string | null>(null)
  const key = JSON.stringify(values)
  useEffect(() => {
    let live = true
    let made: string | null = null
    const ratio = window.devicePixelRatio || 1
    void invoke<Uint8Array>('playgroundPreview', JSON.stringify({ id, properties: JSON.parse(key), scale: 2, maxSide: Math.round(side * ratio) })).then(
      (bytes) => {
        if (!live) return
        made = URL.createObjectURL(new Blob([toBytes(bytes) as BlobPart], { type: 'image/png' }))
        setUrl(made)
      },
      () => undefined,
    )
    return () => {
      live = false
      if (made) {
        const old = made
        setTimeout(() => URL.revokeObjectURL(old), 1000)
      }
    }
  }, [id, invoke, key, revision, side])
  return url
}

function PlaygroundSection({ id, playground, values, onValues }: { id: number; playground: Playground; values: Record<string, unknown>; onValues: (values: Record<string, unknown>) => void }) {
  const { t } = useDesignKit()
  const thumb = usePlaygroundPreview(id, values, 208)
  const set = (name: string, value: unknown) => onValues({ ...values, [name]: value })
  const tried = Object.keys(values).length > 0
  return (
    <>
      <Separator />
      <SectionHeader title={t('Playground')} actions={tried ? [{ icon: RotateCwIcon, label: t('Reset'), onClick: () => onValues({}) }] : []} />
      <div className="design-dev-playground-preview" data-testid="design-dev-playground-preview">{thumb ? <img src={thumb} alt="" data-testid="design-dev-playground-image" /> : null}</div>
      <div style={{ height: 4 }} />
      {playground.properties.map((p) =>
        p.kind === 'variant' ? (
          <Row key={p.name}>
            <span className="design-dev-label">{p.name}</span>
            <MenuSelect {...DROPDOWN} offset={4} value={String(p.value ?? '')} placeholder={String(p.value ?? '')} options={(p.options ?? []).map((o) => ({ value: o, label: o }))} width="100%" label={p.name} testId={`design-dev-play-${p.name}`} onChange={(o) => set(p.name, o)} />
          </Row>
        ) : p.kind === 'boolean' ? (
          <Row key={p.name} height={28}>
            <Checkbox size="2xs" checked={p.value === true} label={p.name} onChange={(on) => set(p.name, on)} />
          </Row>
        ) : p.kind === 'text' ? (
          <Row key={p.name}>
            <span className="design-dev-label">{p.name}</span>
            <TextInput size="2xs" value={String(p.value ?? '')} width="100%" onCommit={(text) => set(p.name, text.slice(0, 10000))} mode="property" onDone={fieldDone} />
          </Row>
        ) : null,
      )}
      <Note>{t('What you try here changes this preview and the code below, not the file')}</Note>
    </>
  )
}

type Link = { language: string; importPath?: string; name: string; template: string }

function ConnectSection({ id, owner, connected }: { id: number; owner: number; connected: boolean }) {
  const { t, run } = useDesignKit()
  const dev = useDev()
  const connectable = ['react', 'leptos', 'vue', 'swiftui', 'compose', 'arkui'].includes(dev.language)
  const links = useQuery<{ id: number; owner: number | null; links: Link[] }>('codeLinks', { id }, { skip: !connected })
  const link = connected ? links?.links.find((l) => l.language === dev.language) : undefined
  const params = { id: owner, language: dev.language }
  const set = async (field: string, value: string) => {
    const answer = await run<{ unknown?: string[] }>('codeConnect.set', { ...params, [field]: value })
    if (answer?.unknown?.length) toast.info(t('Not properties, kept as written: {names}', { names: answer.unknown.join(', ') }))
  }
  const actions = connected
    ? [{ icon: MinusIcon, label: t('Disconnect from code'), onClick: () => void run('codeConnect.remove', params), testId: 'design-dev-disconnect' }]
    : connectable
      ? [{ icon: PlusIcon, label: t('Connect to code'), onClick: () => void run('codeConnect.set', params), testId: 'design-dev-connect' }]
      : []
  return (
    <div data-testid="design-dev-connect-section" data-for={id}>
      <Separator />
      <SectionHeader title={t('Connect to code')} dim={!connected} actions={actions} />
      {!connected ? (
        <Note>{connectable ? t('Link this component to its code component: instances then show your real snippet with their values.') : t('Choose React, Leptos, Vue, SwiftUI, Compose or ArkUI above to connect this component to its code.')}</Note>
      ) : (
        <>
          <div className="design-dev-connected">
            <span className="design-dev-badge" style={{ background: 'var(--design-success)', color: 'var(--design-on-success)' }}>
              {t('Connected')}
            </span>
            <span className="design-dev-connected-from">{link ? (link.importPath ? t('{name} from {path}', { name: link.name, path: link.importPath }) : link.name) : ''}</span>
          </div>
          <SubLabels labels={[t('Import path'), t('Name')]} />
          <Row>
            <TextInput size="2xs" value={link?.importPath ?? ''} placeholder={t('Import path')} width="calc(50% - 4px)" onCommit={(value) => void set('importPath', value)} aria-label={t('Import path')} mode="property" onDone={fieldDone} />
            <TextInput size="2xs" value={link?.name ?? ''} placeholder={t('Component name')} width="calc(50% - 4px)" onCommit={(value) => void set('name', value)} aria-label={t('Component name')} mode="property" onDone={fieldDone} />
          </Row>
          <SubLabels labels={[t('Template')]} />
          <NoteField value={link?.template ?? ''} rows={3} placeholder="<Button size={size}>{label}</Button>" onCommit={(value) => void set('template', value)} />
          <Note>{t('{property} is its value; {property ? "a" : "b"} picks a string. Other {…} stays as written.')}</Note>
        </>
      )}
    </div>
  )
}
