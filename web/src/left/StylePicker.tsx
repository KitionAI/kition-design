/**
 * The style picker (2.2, `widgets/style_picker.rs`): the popover the Design panel's "Styles"
 * buttons open (`stylePicker.open` with `{ ids, slot: fill|stroke|effect|grid|text, y? }`). It lists
 * the local styles of the slot by folder, as a list or a grid, with a search; a click applies one,
 * a hovered text style previews on the canvas, "+" creates one from the selection, and the editor
 * changes a style's name, description, properties and variable bindings. Each enabled library's
 * published styles follow under its name (`styles.libraries`; "This file" heads the local ones
 * then), read-only: a click copies one in and applies it (`library.applyStyle`), and the linked
 * copies this file holds show as their library's row, never among the local styles.
 */
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react'
import { useDesignKit, useInteraction, useQuery, type Interaction } from '../kit/hooks'
import { dispatchUiRequests } from '../kit/requests'
import { CheckIcon, ChevronLeftIcon, Grid3x3Icon, GripVerticalIcon, LayoutGridIcon, ListIcon, PlusIcon, SlidersHorizontalIcon, SparkleIcon, TypeIcon, UnlinkIcon, VariableIcon, type IconComponent } from '@kition/tessera/icons/react'
import { Button, Disclosure, Gallery, IconButton, ListBox, MenuButton, NumberField, TextInput, Textarea, ContextMenu, useLayer, type ListDropTarget } from '@kition/tessera/ui'
import { committed, fieldProps, menuRows, useDropdownButton, type FieldDrag, type MenuEntry } from '../ui'
import { ColorPicker } from '../paint/ColorPicker'
import { usePaintWriter } from '../paint/PaintPicker'
import { paintJson, readPaints, type Paint } from '../paint/paint'
import { parseLetterSpacing, parseLineHeight, trimNum } from '../paint/spacing'
import { SpacingField } from '../paint/Typography'
import { devRefuses } from './dev'
import { RenameInput } from './fields'
import { paintCss } from './swatch'
import { openVariablePicker, VariableList, variableRow } from './VariablePicker'
import { useVariables, type Variables } from './variables'
import { menuReturn, useKeyboardReturn } from '../kit/focus'

export type StyleSlot = 'fill' | 'stroke' | 'effect' | 'grid' | 'text'
export type StylePickerRequest = { ids: number[]; slot: StyleSlot; y?: number; edit?: string }

/** Opens the style picker for `slot` of layers `ids` (`edit`: straight into a style's editor). */
export function openStylePicker(request: StylePickerRequest) {
  dispatchUiRequests([{ kind: 'stylePicker.open', data: request }])
}

type Measure = { unit?: string; value?: number } | string | number | null | undefined
type TextDef = { fontFamily?: string; fontStyle?: string; fontSize?: number; lineHeight?: Measure; letterSpacing?: Measure } & Record<string, unknown>
type StyleJson = { id: string; name: string; description?: string; kind: 'paint' | 'text' | 'effect' | 'grid'; paints?: unknown[]; effects?: Array<{ kind?: string }>; grids?: Array<{ kind?: string; pattern?: string; size?: number; count?: number }>; bound?: Record<string, string> }
type TextStyleJson = { id: string; style: TextDef }
/** A library's published style as `styles.libraries` answers it (text styles carry their properties). */
type LibraryStyleJson = StyleJson & { text?: TextDef }
type VariableLibraries = { copies: { collections: string[]; variables: string[] }; libraries: Array<{ id: string; name: string } & Variables> }
type StyleLibraries = { copies: Record<string, { library: string; style: string }>; libraries: Array<{ id: string; name: string; error: string | null; styles: LibraryStyleJson[] }> }

const W = 240
const TITLES: Record<StyleSlot, string> = { fill: 'Color styles', stroke: 'Color styles', effect: 'Effect styles', grid: 'Grid styles', text: 'Text styles' }
const CREATE: Record<StyleSlot, string> = { fill: 'paint', stroke: 'stroke', effect: 'effect', grid: 'grid', text: 'text' }
const BASE: Record<StyleSlot, string> = { fill: 'Color', stroke: 'Color', effect: 'Effect', grid: 'Grid', text: 'Text' }
const HOLDS: Record<StyleSlot, StyleJson['kind']> = { fill: 'paint', stroke: 'paint', effect: 'effect', grid: 'grid', text: 'text' }
const ICON: Record<StyleSlot, IconComponent> = { fill: SparkleIcon, stroke: SparkleIcon, effect: SparkleIcon, grid: Grid3x3Icon, text: TypeIcon }

/** A style kind's icon. */
function SlotIcon({ slot, size }: { slot: StyleSlot; size: number }) {
  const Glyph = ICON[slot]
  return <Glyph size={size} />
}

/** The list or grid view, shared by every picker (upstream's `style_grid`). */
let gridView = false
/** Folders folded away (upstream's `style_folds`). */
const folds = new Set<string>()

const folderOf = (name: string) => {
  const at = name.lastIndexOf('/')
  return at < 0 ? '' : name.slice(0, at).trim()
}
const leafOf = (name: string) => name.slice(name.lastIndexOf('/') + 1).trim()

/** A line height or letter spacing as upstream labels it ("Auto", "140%", "24"). */
export function measureLabel(m: Measure): string {
  if (m == null) return 'Auto'
  if (typeof m === 'string') return m.toLowerCase() === 'auto' ? 'Auto' : m
  if (typeof m === 'number') return String(Math.round(m * 100) / 100)
  if (m.unit === 'auto' || m.value == null) return 'Auto'
  const v = Math.round(m.value * 100) / 100
  return m.unit === 'percent' ? `${v}%` : String(v)
}

/** A window point under element `el` (where a picker opened from it goes). */
const below = (el: Element | null) => {
  const r = el?.getBoundingClientRect()
  return { x: r?.left ?? 0, y: r?.bottom ?? 0 }
}

const textMeta = (def: TextDef) => `${Math.round((def.fontSize ?? 0) * 100) / 100}/${measureLabel(def.lineHeight)}`

/** The selection's link in `slot`: a style id, null for none, 'mixed' when they differ. */
function linkOf(nodes: Array<{ styles?: Record<string, string | null> }>, slot: StyleSlot): string | null | 'mixed' {
  const links = nodes.map((n) => n.styles?.[slot] ?? null)
  if (!links.length) return null
  return links.every((l) => l === links[0]) ? links[0] : 'mixed'
}

/** A text style's sample, drawn by the engine in its own font (`textPreview`) in the skin's text colour, as an image. */
function TextSample({ id, library, text, size, maxWidth, maxHeight }: { id: string; library?: string; text: string; size: number; maxWidth: number; maxHeight: number }) {
  const { invoke, revision } = useDesignKit()
  const [url, setUrl] = useState<string | null>(null)
  const color = getComputedStyle(document.documentElement).getPropertyValue('--design-text').trim() || '#000000'
  useEffect(() => {
    let live = true
    let made: string | null = null
    const scale = Math.min(Math.max(window.devicePixelRatio || 1, 1), 3)
    void invoke<Uint8Array>('textPreview', JSON.stringify({ styleId: id, ...(library ? { library } : {}), size, text, color, scale, maxWidth, maxHeight }))
      .then((bytes) => {
        if (!live) return
        made = URL.createObjectURL(new Blob([bytes as BlobPart], { type: 'image/png' }))
        setUrl(made)
      })
      .catch(() => live && setUrl(null))
    return () => {
      live = false
      if (made) URL.revokeObjectURL(made)
    }
  }, [color, id, invoke, library, maxHeight, maxWidth, revision, size, text])
  if (!url) return <span className="design-style-sample-text">{text}</span>
  // Drawn at the display's scale: shown at its size in CSS pixels.
  const scale = Math.min(Math.max(window.devicePixelRatio || 1, 1), 3)
  return (
    <img
      className="design-style-sample"
      src={url}
      alt={text}
      style={{ maxWidth, maxHeight }}
      draggable={false}
      onLoad={(event) => {
        const img = event.currentTarget
        img.style.width = `${img.naturalWidth / scale}px`
        img.style.height = `${img.naturalHeight / scale}px`
      }}
    />
  )
}

export function StylePicker({ request, onClose }: { request: StylePickerRequest; onClose: () => void }) {
  // Closed, the keyboard is the editor's again (its search had it).
  useKeyboardReturn()
  const designKit = useDesignKit()
  const { t, run, inspect } = designKit
  const { ids, slot } = request
  const all = useQuery<StyleJson[]>('styles')
  const textStyles = useQuery<{ styles: TextStyleJson[] }>('textStyles', {}, { skip: slot !== 'text' })
  const libraryAnswer = useQuery<StyleLibraries>('styles.libraries', { type: HOLDS[slot] })
  const variableLibraries = useQuery<VariableLibraries>('variables.libraries', {}, { skip: !(slot === 'fill' || slot === 'stroke') })
  const selection = useQuery<{ nodes?: Array<{ styles?: Record<string, string | null> }> }>('selection')
  const vars = useVariables()
  const [query, setQuery] = useState('')
  const [edit, setEdit] = useState<{ id: string; name: string; description: string; focus: boolean } | null>(null)
  const [, setTick] = useState(0)
  const [paintEdit, setPaintEdit] = useState<{ style: string; index: number } | null>(null)
  const panel = useRef<HTMLDivElement>(null)
  const previewing = useRef(false)
  const styles = useMemo(() => (Array.isArray(all) ? all : []), [all])
  const copies = libraryAnswer?.copies ?? {}
  const defs = useMemo(() => new Map((textStyles?.styles ?? []).map((s) => [s.id, s.style])), [textStyles])
  const link = linkOf(selection?.nodes ?? [], slot)
  const paints = slot === 'fill' || slot === 'stroke'
  const hasGrid = paints || slot === 'text'
  const grid = hasGrid && gridView

  // Where it opens: left of the right panel, at the pointer's height.
  const [at, setAt] = useState<{ left: number; top: number }>({ left: 0, top: 48 })
  useLayoutEffect(() => {
    const right = document.querySelector('.design-right')?.getBoundingClientRect()
    const rightWidth = right ? window.innerWidth - right.left : 240
    const y = (request.y ?? 152) - 12
    setAt({ left: window.innerWidth - rightWidth - W - 32 - (paintEdit ? 260 : 0), top: Math.max(48, Math.min(y, Math.max(48, window.innerHeight - 460))) })
  }, [request.y, paintEdit])

  const commitEdit = () => {
    if (!edit) return
    const style = styles.find((s) => s.id === edit.id)
    if (!style) return
    const params: Record<string, unknown> = { style: edit.id }
    const name = edit.name.trim()
    if (name && name !== style.name) params.name = name
    if (edit.description !== (style.description ?? '')) params.description = edit.description
    if (Object.keys(params).length > 1) void run('style.set', params)
  }
  const endPreview = () => {
    if (!previewing.current) return
    previewing.current = false
    void run('text.endPreview', {})
  }
  const close = () => {
    endPreview()
    commitEdit()
    onClose()
  }
  const latestClose = useRef(close)
  latestClose.current = close

  // Closes on a press outside (and outside the layers opened over it: Tessera's layer stack),
  // Escape while it is the topmost layer, and a change of the selection.
  const layer = useLayer(true, panel, { onPressOutside: () => latestClose.current(), onEscape: () => latestClose.current() })
  const selectionKey = inspect.selection.join(',')
  const opened = useRef(selectionKey)
  useEffect(() => {
    if (selectionKey !== opened.current) latestClose.current()
  }, [selectionKey])

  useEffect(() => {
    if (request.edit) {
      const style = styles.find((s) => s.id === request.edit)
      if (style) setEdit({ id: style.id, name: style.name, description: style.description ?? '', focus: false })
    }
    // Once, when the styles arrive.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [request.edit, all === null])

  const apply = (style: StyleJson) => {
    endPreview()
    if (devRefuses(designKit, 'style.apply')) return
    void run('style.apply', { ids, style: style.id, ...(paints ? { target: slot } : {}) })
    close()
  }
  /** A library's style: copied in and applied (upstream `Key::apply`). */
  const applyLibrary = (library: string, style: StyleJson) => {
    endPreview()
    if (devRefuses(designKit, 'library.applyStyle')) return
    void run('library.applyStyle', { library, style: style.id, ids, ...(paints ? { target: slot } : {}) })
    close()
  }
  const preview = (style: StyleJson | null, library?: string) => {
    if (slot !== 'text') return
    if (!style) {
      endPreview()
      return
    }
    previewing.current = true
    if (library) void run('text.preview', { command: 'library.applyStyle', params: { library, style: style.id, ids } })
    else void run('text.preview', { command: 'style.apply', params: { ids, style: style.id } })
  }
  const create = async () => {
    if (devRefuses(designKit, 'style.add')) return
    let n = 1
    while (styles.some((s) => s.name === `${BASE[slot]} ${n}`)) n += 1
    const name = `${BASE[slot]} ${n}`
    const made = await run<{ id?: string }>('style.add', { type: CREATE[slot], name, ...(ids[0] != null ? { from: ids[0] } : {}) })
    if (made?.id) {
      setQuery('')
      setEdit({ id: made.id, name, description: '', focus: true })
    }
  }

  const q = query.trim().toLowerCase()
  const fits = (s: StyleJson) => s.kind === HOLDS[slot] && (q === '' || s.name.toLowerCase().includes(q))
  // This file's own styles: its linked library copies show under their library.
  const offered = styles.filter((s) => !copies[s.id] && fits(s))
  const libraries = (libraryAnswer?.libraries ?? []).map((l) => ({ ...l, styles: l.styles.filter(fits) })).filter((l) => l.styles.length > 0)
  const byFolder = (list: StyleJson[]) => {
    const folders: Array<[string, StyleJson[]]> = []
    for (const s of list) {
      const f = folderOf(s.name)
      const found = folders.find(([g]) => g === f)
      if (found) found[1].push(s)
      else folders.push([f, [s]])
    }
    return folders.sort((a, b) => Number(a[0] !== '') - Number(b[0] !== ''))
  }
  /** Whether the selection's link in this slot is `style` (a library row: this file's copy of it). */
  const isApplied = (style: StyleJson, library?: string) => {
    if (link === null || link === 'mixed') return false
    if (!library) return link === style.id
    const copy = copies[link]
    return copy?.library === library && copy.style === style.id
  }
  // This file's colour variables (not its linked library copies), then each library's
  // (upstream `variable_ui::groups`: "{library} · {collection}", a click copies one in and binds it).
  const linkedVars = new Set(variableLibraries?.copies.variables ?? [])
  const colorVar = (v: Variables['variables'][number]) => v.resolvedType === 'color' && (q === '' || v.name.toLowerCase().includes(q))
  const colorVars = paints ? vars.variables.filter((v) => !linkedVars.has(v.id) && colorVar(v)) : []
  const libraryColorVars = paints
    ? (variableLibraries?.libraries ?? []).flatMap((l) => l.collections.map((c) => ({ library: l, collection: c, list: l.variables.filter((v) => v.collection === c.id && colorVar(v)) }))).filter((g) => g.list.length > 0)
    : []

  const iconButton = (Glyph: IconComponent, label: string, onClick: () => void, testId?: string) => (
    <IconButton size="2xs" icon={Glyph} iconSize={14} className="design-dark-icon" label={label} tooltip="none" data-tip={label} onClick={onClick} data-testid={testId} />
  )

  const row = (s: LibraryStyleJson, library?: string) => {
    const def = library ? s.text : defs.get(s.id)
    const applied = isApplied(s, library)
    // Library styles are read-only here (upstream: no editor, no menu).
    const pick = () => (library ? applyLibrary(library, s) : apply(s))
    const tip = s.description ? s.description : def ? `${s.name}\n${def.fontFamily ?? ''} ${def.fontStyle ?? ''} · ${textMeta(def)}` : s.bound && Object.keys(s.bound).length ? `${s.name}\n${t('Uses variables: each layer shows them in its own mode')}` : undefined
    return (
      <div
        key={s.id}
        className="design-style-row"
        role="button"
        tabIndex={0}
        data-text={def ? true : undefined}
        data-tip={tip}
        data-testid={library ? `design-library-style-${library}-${s.id}` : `design-style-${s.id}`}
        data-library={library}
        data-applied={applied || undefined}
        onClick={pick}
        onKeyDown={(event) => event.key === 'Enter' && pick()}
        onContextMenu={(event) => {
          event.preventDefault()
          if (library) return
          endPreview()
          setEdit({ id: s.id, name: s.name, description: s.description ?? '', focus: false })
        }}
        onPointerEnter={() => preview(s, library)}
        onPointerLeave={() => preview(null)}
      >
        {def ? (
          <>
            <span className="design-style-row-sample">
              <TextSample id={s.id} library={library} text={leafOf(s.name)} size={Math.min(Math.max(def.fontSize ?? 12, 6), 16)} maxWidth={150} maxHeight={28} />
            </span>
            <span className="design-style-row-meta">{textMeta(def)}</span>
          </>
        ) : (
          <>
            {s.kind === 'paint' ? <span className="design-left-swatch design-style-row-lead" style={{ background: paintCss(s.paints?.[s.paints.length - 1]) }} /> : <span className="design-style-row-lead"><SlotIcon slot={slot} size={14} /></span>}
            <span className="design-style-row-name">{leafOf(s.name)}</span>
          </>
        )}
        {s.bound && Object.keys(s.bound).length ? (
          <span className="design-style-row-var">
            <VariableIcon size={11} />
          </span>
        ) : null}
        {library ? null : (
          <IconButton
            size="2xs"
            icon={SlidersHorizontalIcon}
            iconSize={14}
            className="design-dark-icon design-style-row-edit"
            label={t('Edit style')}
            tooltip="none"
            data-tip={t('Edit style')}
            onClick={(event) => {
              event.stopPropagation()
              endPreview()
              setEdit({ id: s.id, name: s.name, description: s.description ?? '', focus: false })
            }}
            data-testid={`design-style-edit-${s.id}`}
          />
        )}
        {applied ? (
          <span className="design-style-row-check">
            <CheckIcon size={12} />
          </span>
        ) : null}
      </div>
    )
  }

  /** The grid view: Tessera's Gallery of swatches (or "Ag" samples of text styles); a click applies, a right-click edits. */
  const tiles = (list: LibraryStyleJson[], library?: string) => {
    const defOf = (s: LibraryStyleJson) => (library ? s.text : defs.get(s.id))
    const byKey = new Map(list.map((s) => [s.id, s]))
    const text = list.some((s) => defOf(s))
    return (
      <Gallery
        label={t(TITLES[slot])}
        className="design-style-grid"
        cellSize={text ? { width: 54, height: 44 } : 24}
        gap={6}
        tooltip="none"
        items={list.map((s) => {
          const def = defOf(s)
          return {
            key: s.id,
            label: s.name,
            preview: def ? <TextSample id={s.id} library={library} text="Ag" size={Math.min(def.fontSize ?? 12, 24)} maxWidth={48} maxHeight={40} /> : <span />,
            className: 'design-style-tile',
            style: def ? undefined : { background: paintCss(s.paints?.[s.paints.length - 1]) },
            testId: library ? `design-library-style-${library}-${s.id}` : `design-style-${s.id}`,
            data: { text: def ? 'true' : undefined, applied: isApplied(s, library) ? 'true' : undefined, library, tip: def ? `${s.name}\n${def.fontFamily ?? ''} ${def.fontStyle ?? ''} · ${textMeta(def)}` : s.name },
          }
        })}
        onPick={(key) => {
          const s = byKey.get(key)
          if (s) (library ? applyLibrary(library, s) : apply(s))
        }}
        onContextMenu={(key) => {
          const s = byKey.get(key)
          if (s && !library) setEdit({ id: s.id, name: s.name, description: s.description ?? '', focus: false })
        }}
        onHover={(key) => preview(key ? (byKey.get(key) ?? null) : null, library)}
      />
    )
  }

  /** One source's styles by folder (`library`: an enabled library's id; its folds are its own). */
  const section = (list: LibraryStyleJson[], library?: string) =>
    byFolder(list).map(([f, items]) => {
      const key = library ? `${library}/${f}` : f
      const closed = q === '' && folds.has(key)
      const shown = grid ? tiles(items, library) : items.map((s) => row(s, library))
      return f ? (
        <Disclosure
          key={key}
          title={f.split('/').map((p) => p.trim()).join(' / ')}
          className="design-style-fold"
          open={!closed}
          onOpenChange={() => {
            // A search shows every folder open.
            if (q) return
            if (!folds.delete(key)) folds.add(key)
            setTick((n) => n + 1)
          }}
          chevronSize={10}
          triggerProps={{ className: 'design-style-folder' }}
        >
          {shown}
        </Disclosure>
      ) : (
        <div key={key || '*'}>{shown}</div>
      )
    })

  let body: ReactNode
  const editing = edit ? styles.find((s) => s.id === edit.id) : null
  if (edit && editing) {
    body = (
      <StyleEditor
        style={editing}
        def={defs.get(editing.id) ?? null}
        name={edit.name}
        description={edit.description}
        focus={edit.focus}
        onName={(name) => setEdit({ ...edit, name, focus: false })}
        onDescription={(description) => setEdit({ ...edit, description, focus: false })}
        onBack={() => {
          commitEdit()
          setEdit(null)
        }}
        onPaint={(index) => {
          commitEdit()
          setPaintEdit({ style: editing.id, index })
        }}
        hasSelection={ids.length > 0}
        firstId={ids[0]}
        onDeleted={() => setEdit(null)}
      />
    )
  } else {
    body = (
      <>
        <div className="design-dark-header">
          <span className="design-dark-popover-title">{t(TITLES[slot])}</span>
          <span style={{ flex: 1 }} />
          {hasGrid
            ? iconButton(grid ? ListIcon : LayoutGridIcon, t(grid ? 'Show as list' : 'Show as grid'), () => {
                gridView = !gridView
                setTick((n) => n + 1)
                // Upstream's search keeps the keyboard.
                document.querySelector<HTMLInputElement>('[data-testid="design-style-search"]')?.focus()
              }, 'design-style-view')
            : null}
          {link !== null ? iconButton(UnlinkIcon, t('Detach style'), () => void run('style.detach', { ids, which: slot }), 'design-style-detach') : null}
          {iconButton(PlusIcon, t(slot === 'text' ? 'Create style from the selected text' : 'Create style'), () => void create(), 'design-style-create')}
        </div>
        <TextInput size="2xs" className="design-dark-search" value={query} placeholder={t('Search')} aria-label={t('Search')} autoFocus spellCheck={false} onChange={(event) => setQuery(event.target.value)} data-testid="design-style-search" />
        <div className="design-dark-popover-scroll" style={{ maxHeight: 320 }}>
          {offered.length === 0 && libraries.length === 0 ? (
            <div className="design-dark-caption">
              {styles.some((s) => s.kind === HOLDS[slot]) || (libraryAnswer?.libraries ?? []).some((l) => l.styles.length > 0)
                ? t('No matching styles')
                : slot === 'text'
                  ? t('No text styles yet. Click + to create one from the selected text.')
                  : t('No styles yet. Click + to create one from the selection.')}
            </div>
          ) : null}
          {offered.length && libraries.length ? <div className="design-dark-caption" data-testid="design-style-section-local">{t('This file')}</div> : null}
          {section(offered)}
          {libraries.map((l) => (
            <div key={l.id} data-testid={`design-style-library-${l.id}`}>
              <div className="design-dark-caption" style={{ marginTop: 6 }}>{l.name}</div>
              {section(l.styles, l.id)}
            </div>
          ))}
          {colorVars.length || libraryColorVars.length ? <div className="design-dark-caption" style={{ marginTop: 6 }}>{t('Color variables')}</div> : null}
          {colorVars.length || libraryColorVars.length ? (
            <VariableList
              label={t('Color variables')}
              groups={[
                ...vars.collections.map((c) => ({ key: c.id, label: c.name, rows: colorVars.filter((v) => v.collection === c.id).map((v) => variableRow(vars, v, t)) })),
                ...libraryColorVars.map(({ library, collection, list }) => ({
                  key: `${library.id}/${collection.id}`,
                  label: `${library.name} · ${collection.name}`,
                  testId: `design-style-library-variables-${library.id}`,
                  rows: list.map((v) => ({ ...variableRow(library, v, t), key: `${library.id}|${v.id}` })),
                })),
              ].filter((group) => group.rows.length > 0)}
              onPick={(key) => {
                const at = key.indexOf('|')
                if (at < 0) {
                  void run('variable.bind', { ids, field: slot, variable: key })
                  close()
                  return
                }
                if (devRefuses(designKit, 'library.bindVariable')) return
                void run('library.bindVariable', { library: key.slice(0, at), variable: key.slice(at + 1), ids, field: slot })
                close()
              }}
            />
          ) : null}
        </div>
      </>
    )
  }

  return (
    <>
      <div ref={panel} className="design-dark-popover design-style-picker design-layer" style={at} role="dialog" aria-label={t(TITLES[slot])} data-testid="design-style-picker" onPointerLeave={() => preview(null)} onKeyDown={layer.onKeyDown}>
        {body}
      </div>
      {paintEdit ? <StylePaint styleId={paintEdit.style} index={paintEdit.index} styles={styles} onClose={() => setPaintEdit(null)} /> : null}
    </>
  )
}

/** The colour picker for paint `index` of a paint style: drags are one step. */
function StylePaint({ styleId, index, styles, onClose }: { styleId: string; index: number; styles: StyleJson[]; onClose: () => void }) {
  const style = styles.find((s) => s.id === styleId)
  const list = readPaints(style?.paints ?? [])
  // Drags are one step, ended even when the picker unmounts mid-drag.
  const write = usePaintWriter('Edit style')
  const paint = list[index]
  if (!style || !paint) return null
  const value = (next: Paint) => list.map((p, i) => paintJson(i === index ? next : p))
  return (
    <ColorPicker
      paint={paint}
      onClose={onClose}
      onChange={(next, phase) => write('style.set', { style: styleId, value: value(next) }, phase, null)}
      // Escape mid-drag closes the picker; the drag still ends as one step (usePaintWriter).
      dragEscape="close"
      testId="design-style-color"
    />
  )
}

type EditorProps = {
  style: StyleJson
  def: TextDef | null
  name: string
  description: string
  focus: boolean
  onName: (name: string) => void
  onDescription: (description: string) => void
  onBack: () => void
  onPaint: (index: number) => void
  hasSelection: boolean
  firstId: number | undefined
  onDeleted: () => void
}

const EFFECT_LABELS: Record<string, string> = { dropShadow: 'Drop shadow', innerShadow: 'Inner shadow', layerBlur: 'Layer blur', backgroundBlur: 'Background blur', noise: 'Noise', texture: 'Texture', glass: 'Glass' }

function StyleEditor({ style, def, name, description, focus, onName, onDescription, onBack, onPaint, hasSelection, firstId, onDeleted }: EditorProps) {
  const designKit = useDesignKit()
  const { t, run } = designKit
  const vars = useVariables()
  const nameField = useRef<HTMLInputElement>(null)
  useLayoutEffect(() => {
    if (!focus) return
    nameField.current?.focus()
    nameField.current?.select()
  }, [focus])
  const bindCell = (field: string, kind: 'color' | 'number' | 'string') => {
    const bound = style.bound?.[field]
    if (bound) {
      const full = vars.variables.find((v) => v.id === bound)?.name ?? bound
      return (
        <Button size="3xs" variant="ghost" className="design-style-bound" data-tip={t('Bound to {name}. Click to detach the variable.', { name: full })} onClick={(event) => (event.stopPropagation(), void run('style.bind', { style: style.id, field }))}>
          <VariableIcon size={11} />
          <span>{full.split('/').pop()}</span>
        </Button>
      )
    }
    return (
      <IconButton
        size="2xs"
        icon={VariableIcon}
        iconSize={12}
        className="design-dark-icon design-style-bind"
        label={t('Apply variable')}
        tooltip="none"
        data-tip={t('Apply variable')}
        onClick={(event) => {
          event.stopPropagation()
          const r = (event.currentTarget.parentElement ?? event.currentTarget).getBoundingClientRect()
          openVariablePicker({ target: { style: { style: style.id, field } }, kind, x: r.left, y: r.bottom })
        }}
      />
    )
  }
  let properties: ReactNode = null
  if (style.kind === 'paint') {
    const list = readPaints(style.paints ?? [])
    properties = list.length ? (
      list
        .map((p, i) => (
          <div key={i} className="design-style-prop" data-click role="button" onClick={() => onPaint(i)}>
            <span className="design-left-swatch" style={{ background: paintCss(style.paints?.[i]) }} />
            <span>{`${t(p.type === 'solid' ? 'Solid' : p.type === 'image' ? 'Image' : 'Gradient')}  ${Math.round((p.opacity ?? 1) * 100)}%`}</span>
            {p.type === 'solid' ? bindCell(`fills/${i}/color`, 'color') : null}
          </div>
        ))
        .reverse()
    ) : (
      <div className="design-dark-caption">{t('No paints')}</div>
    )
  } else if (style.kind === 'effect') {
    properties = (style.effects ?? [])
      .map((fx, i) => {
        const kind = fx.kind ?? ''
        const field = /shadow/i.test(kind) ? `effects/${i}/color` : /blur/i.test(kind) ? `effects/${i}/radius` : null
        return (
          <div key={i} className="design-style-prop">
            <SparkleIcon size={14} />
            <span>{t(EFFECT_LABELS[kind] ?? kind)}</span>
            {field ? bindCell(field, /color$/.test(field) ? 'color' : 'number') : null}
          </div>
        )
      })
      .reverse()
  } else if (style.kind === 'grid') {
    properties = (style.grids ?? []).map((g, i) => {
      const kind = (g.pattern ?? g.kind ?? 'grid').toLowerCase()
      const label = kind.startsWith('col') ? t('Columns {count}', { count: g.count ?? 0 }) : kind.startsWith('row') ? t('Rows {count}', { count: g.count ?? 0 }) : t('Grid {size}', { size: g.size ?? 0 })
      return (
        <div key={i} className="design-style-prop">
          <Grid3x3Icon size={14} />
          <span>{label}</span>
          {bindCell(`layoutGrids/${i}/size`, 'number')}
        </div>
      )
    })
  } else if (def) {
    properties = <TextProperties style={style} def={def} bindCell={bindCell} />
  }
  return (
    <div className="design-style-editor" data-testid="design-style-editor">
      <div className="design-dark-header">
        <IconButton size="2xs" icon={ChevronLeftIcon} iconSize={14} className="design-dark-icon" label={t('Back to styles')} tooltip="none" data-tip={t('Back to styles')} onClick={onBack} data-testid="design-style-back" />
        <span className="design-dark-popover-title" style={{ marginLeft: 6 }}>{t('Edit style')}</span>
      </div>
      <div className="design-dark-caption">{t('Name')}</div>
      <TextInput ref={nameField} size="2xs" className="design-dark-search" value={name} aria-label={t('Name')} spellCheck={false} onChange={(event) => onName(event.target.value)} data-testid="design-style-name" onKeyDown={(event) => event.key === 'Enter' && onBack()} />
      <div className="design-dark-caption">{t('Description')}</div>
      <Textarea size="2xs" className="design-dark-search" rows={2} value={description} aria-label={t('Description')} onChange={(event) => onDescription(event.target.value)} data-testid="design-style-description" />
      <div className="design-dark-caption">{t('Properties')}</div>
      {properties}
      <div className="design-style-buttons">
        {hasSelection && firstId != null ? (
          <Button size="2xs" variant="ghost" className="design-dark-button" data-tip={t('Take the values from the first selected layer')} onClick={() => void run('style.set', { style: style.id, from: firstId })}>
            {t('Update from selection')}
          </Button>
        ) : null}
        <Button
          size="2xs"
          variant="ghost"
          className="design-dark-button"
          data-tip={t('Delete the style (layers keep their values)')}
          onClick={() => {
            if (devRefuses(designKit, 'style.delete')) return
            void run('style.delete', { style: style.id })
            onDeleted()
          }}
          data-testid="design-style-delete"
        >
          {t('Delete')}
        </Button>
      </div>
    </div>
  )
}

/** A text style's properties: sample, font family and style, size, line height, letter spacing. */
function TextProperties({ style, def, bindCell }: { style: StyleJson; def: TextDef; bindCell: (field: string, kind: 'color' | 'number' | 'string') => ReactNode }) {
  const { t, run } = useDesignKit()
  const families = useQuery<{ families: Array<{ family: string; styles: string[] }> }>('fontFamilies')
  const [menu, setMenu] = useState<{ anchor: Element; items: MenuEntry[] } | null>(null)
  const set = (change: Partial<TextDef>) => void run('style.set', { style: style.id, value: { ...def, ...change } })
  // Line height and letter spacing: the Typography panel's fields (spacing.rs), a scrub one step.
  const lineHeight = measureLabel(def.lineHeight)
  const letterSpacing = measureLabel(def.letterSpacing)
  const lineHeightIn = (v: number) => (lineHeight.endsWith('%') ? `${trimNum(Math.max(0, v))}%` : Math.max(0, v))
  const letterSpacingIn = (v: number) => (letterSpacing.endsWith('%') ? `${trimNum(v)}%` : v)
  const lineHeightScrub = useStyleScrub(style.id, def, 'Line height', (v) => ({ lineHeight: lineHeightIn(v) }))
  const letterSpacingScrub = useStyleScrub(style.id, def, 'Letter spacing', (v) => ({ letterSpacing: letterSpacingIn(v) }))
  const family = families?.families.find((f) => f.family === def.fontFamily)
  const bound = (field: string) => style.bound?.[field]
  const familyMenu = useDropdownButton({ label: def.fontFamily ?? '', ariaLabel: t('Font'), tip: t('Font'), width: '100%' })
  const styleMenu = useDropdownButton({ label: def.fontStyle ?? '', ariaLabel: t('Font style'), tip: t('Font style'), width: (W - 8) / 2 })
  return (
    <div className="design-style-text">
      <div className="design-style-text-sample">
        <TextSample id={style.id} text="Ag" size={Math.min(def.fontSize ?? 12, 28)} maxWidth={60} maxHeight={36} />
        <span>
          {def.fontFamily} {def.fontStyle}
          <br />
          {textMeta(def)}
        </span>
      </div>
      {bound('fontFamily') ? (
        <div className="design-style-field-row">{bindCell('fontFamily', 'string')}</div>
      ) : (
        <MenuButton {...familyMenu.props}>
          {familyMenu.open
            ? menuRows([
                { label: t('Apply variable'), onSelect: () => openVariablePicker({ target: { style: { style: style.id, field: 'fontFamily' } }, kind: 'string', ...below(familyMenu.button.current) }) },
                { type: 'separator' },
                ...(families?.families ?? []).map((f) => ({
                  label: f.family,
                  checked: f.family === def.fontFamily,
                  onSelect: () => set({ fontFamily: f.family, ...(f.styles.length && !f.styles.includes(def.fontStyle ?? '') ? { fontStyle: f.styles.find((s) => s.toLowerCase() === 'regular') ?? f.styles[0] } : {}) }),
                })),
              ])
            : null}
        </MenuButton>
      )}
      <div className="design-style-field-row">
        {bound('fontStyle') ? (
          bindCell('fontStyle', 'string')
        ) : (
          <MenuButton {...styleMenu.props}>
            {styleMenu.open
              ? menuRows([
                  { label: t('Apply variable'), onSelect: () => openVariablePicker({ target: { style: { style: style.id, field: 'fontStyle' } }, kind: 'string', ...below(styleMenu.button.current) }) },
                  { type: 'separator' },
                  ...(family?.styles ?? []).map((s) => ({ label: s, checked: s === def.fontStyle, onSelect: () => set({ fontStyle: s }) })),
                ])
              : null}
          </MenuButton>
        )}
        {bound('fontSize') ? bindCell('fontSize', 'number') : <NumberField {...fieldProps(def.fontSize ?? null)} label={t('Size')} width={(W - 8) / 2} min={1} max={5000} onChange={committed((fontSize) => set({ fontSize }))} />}
      </div>
      <div className="design-style-field-row">
        {bound('lineHeight') ? (
          bindCell('lineHeight', 'number')
        ) : (
          <SpacingField glyph="lineHeight" tip={t('Line height')} value={lineHeight} read={(text) => parseLineHeight(text, lineHeight)} unit={lineHeightIn} onCommit={(lineHeight) => set({ lineHeight })} scrub={lineHeightScrub} width={(W - 8) / 2} />
        )}
        {bound('letterSpacing') ? (
          bindCell('letterSpacing', 'number')
        ) : (
          <SpacingField glyph="letterSpacing" tip={t('Letter spacing')} value={letterSpacing} read={(text) => parseLetterSpacing(text, letterSpacing)} unit={letterSpacingIn} onCommit={(letterSpacing) => set({ letterSpacing })} scrub={letterSpacingScrub} width={(W - 8) / 2} />
        )}
      </div>
      {menu ? <ContextMenu anchor={menu.anchor} minWidth={200} portal returnFocus={menuReturn} onClose={() => setMenu(null)}>{menuRows(menu.items)}</ContextMenu> : null}
    </div>
  )
}

/** A text style field's scrub: live `style.set` in one interaction (one undo step; Escape takes it back). */
function useStyleScrub(styleId: string, def: TextDef, label: string, make: (v: number) => Partial<TextDef>): FieldDrag {
  const interaction = useInteraction()
  const { t } = useDesignKit()
  const active = useRef<Interaction | null>(null)
  const latest = useRef({ def, make })
  latest.current = { def, make }
  return {
    begin: () => {
      active.current = interaction(t(label))
    },
    move: (v) => active.current?.update('style.set', { style: styleId, value: { ...latest.current.def, ...latest.current.make(v) } }),
    end: (cancelled) => {
      const i = active.current
      active.current = null
      void (cancelled ? i?.cancel() : i?.commit())
    },
  }
}

const LOCAL_GROUPS: Array<[StyleSlot, string]> = [
  ['text', 'Text styles'],
  ['fill', 'Color styles'],
  ['effect', 'Effect styles'],
  ['grid', 'Grid styles'],
]

/**
 * The Design panel's local styles with nothing selected (`style_picker.rs` `local_styles`): per type a
 * 24 px label, folder captions, 28 px rows (swatch or icon, the leaf name, a text style's size and
 * line height); a click opens the style's editor, a right-click offers Edit, Duplicate and Delete.
 * A row dragged by its grip (the 16 px strip left of it) moves within its type, into the folder it
 * lands in (`style.move`); a right-click on a folder renames it (`style.renameFolder`).
 */
export function LocalStyles() {
  const all = useQuery<StyleJson[]>('styles')
  const textStyles = useQuery<{ styles: TextStyleJson[] }>('textStyles')
  const defs = useMemo(() => new Map((textStyles?.styles ?? []).map((s) => [s.id, s.style])), [textStyles])
  // Linked library copies are the library's, not this file's (upstream `library::local_styles`).
  const copies = useQuery<StyleLibraries>('styles.libraries')?.copies ?? {}
  const styles = (Array.isArray(all) ? all : []).filter((s) => !copies[s.id])
  return (
    <div className="design-local-styles" data-testid="design-local-styles">
      {LOCAL_GROUPS.map(([slot, title]) => {
        const list = styles.filter((s) => s.kind === HOLDS[slot])
        return list.length ? <LocalStyleGroup key={slot} slot={slot} title={title} list={list} defs={defs} /> : null
      })}
    </div>
  )
}

function LocalStyleGroup({ slot, title, list, defs }: { slot: StyleSlot; title: string; list: StyleJson[]; defs: Map<string, TextDef> }) {
  const designKit = useDesignKit()
  const { t, run } = designKit
  const [menu, setMenu] = useState<{ x: number; y: number; style: StyleJson } | null>(null)
  const [folderMenu, setFolderMenu] = useState<{ x: number; y: number; folder: string } | null>(null)
  const [renaming, setRenaming] = useState<string | null>(null)
  const folders: Array<[string, StyleJson[]]> = []
  for (const s of list) {
    const f = folderOf(s.name)
    const at = folders.find(([name]) => name === f)
    if (at) at[1].push(s)
    else folders.push([f, [s]])
  }
  // Top-level styles first, as upstream's `by_folder`.
  folders.sort((a, b) => (a[0] === '' ? -1 : b[0] === '' ? 1 : 0))
  const shown = folders.flatMap(([, items]) => items)
  const edit = (s: StyleJson) => {
    const el = document.querySelector(`[data-testid="design-local-style-${s.id}"]`)
    openStylePicker({ ids: [], slot, edit: s.id, y: el?.getBoundingClientRect().top ?? 0 })
  }
  /** `style.move` for a style dropped at `target` (`drop_move`): into the folder of the row above the gap (or below it at the top), before the row below; null where it is already. */
  const moveTo = (id: string, target: ListDropTarget): Record<string, unknown> | null => {
    const from = shown.findIndex((s) => s.id === id)
    const at = shown.findIndex((s) => s.id === target.key)
    if (from < 0 || at < 0) return null
    const gap = target.position === 'after' ? at + 1 : at
    if (gap === from || gap === from + 1) return null
    const to = gap > from ? gap - 1 : gap
    const rest = shown.filter((_, i) => i !== from)
    const below = rest[to]
    const near = rest[to - 1] ?? below
    if (!near) return null
    const params: Record<string, unknown> = { styles: [id], folder: folderOf(near.name) }
    if (below) params.before = below.id
    return params
  }
  // A right-click opens the style's menu; it does not open its editor.
  const rightPress = useRef(false)
  const [dragging, setDragging] = useState(false)

  return (
    <div className="design-local-styles-group" data-testid={`design-local-styles-${slot}`}>
      <div className="design-local-styles-label">{t(title)}</div>
      <div
        className="design-local-styles-wrap"
        onPointerDownCapture={(event) => {
          rightPress.current = event.button === 2
        }}
      >
        <ListBox
          label={t(title)}
          className="design-local-styles-list"
          rows={shown.map((s) => {
            const folder = folderOf(s.name)
            const def = defs.get(s.id)
            const paint = s.paints?.[s.paints.length - 1]
            return {
              key: s.id,
              label: leafOf(s.name),
              group: folder || undefined,
              className: 'design-local-style',
              labelClassName: 'design-local-style-name',
              style: { paddingLeft: 16 + (folder ? 12 : 0) },
              testId: `design-local-style-${s.id}`,
              data: { tip: dragging ? undefined : s.description ? `${s.name}\n${s.description}` : s.name },
              lead: (
                <>
                  <span className="design-local-style-grip" data-testid={`design-local-style-grip-${s.id}`}>
                    <GripVerticalIcon size={12} />
                  </span>
                  {slot === 'fill' ? <span className="design-left-swatch design-local-style-swatch" style={{ background: paintCss(paint) }} /> : <SlotIcon slot={slot} size={16} />}
                </>
              ),
              trailing: def ? <span className="design-local-style-meta">{textMeta(def)}</span> : undefined,
            }
          })}
          groups={folders
            .filter(([folder]) => folder !== '')
            .map(([folder]) => ({
              key: folder,
              text: folder,
              className: 'design-local-styles-folder-group',
              label:
                renaming === folder ? (
                  <RenameInput
                    value={folder}
                    label={t('Rename')}
                    style={{ left: 16, right: 16, top: 2, bottom: 2 }}
                    testId="design-local-folder-rename"
                    onDone={(name) => {
                      setRenaming(null)
                      if (name != null) void run('style.renameFolder', { folder, name })
                    }}
                  />
                ) : (
                  <span
                    className="design-local-styles-folder design-s11"
                    data-tip={folder}
                    onContextMenu={(event) => {
                      event.preventDefault()
                      setFolderMenu({ x: event.clientX, y: event.clientY, folder })
                    }}
                    data-testid={`design-local-folder-${folder}`}
                  >
                    {folder}
                  </span>
                ),
            }))}
          selected={[]}
          // The arrows move; Enter, Space or a click opens the style's editor.
          selectionFollowsFocus={false}
          onSelect={(_keys, { key }) => {
            const style = shown.find((s) => s.id === key)
            if (rightPress.current) {
              rightPress.current = false
              return
            }
            if (style) edit(style)
          }}
          onContextMenu={(key, event) => {
            rightPress.current = false
            const style = shown.find((s) => s.id === key)
            const point = 'clientX' in event ? { x: event.clientX, y: event.clientY } : (() => {
              const rect = (event.target as Element).getBoundingClientRect()
              return { x: rect.left + 16, y: rect.bottom }
            })()
            if (style) setMenu({ ...point, style })
          }}
          dropPositions="between"
          pointerDrag={{
            // Only the grip drags; a press elsewhere on the row (or a click on the grip) opens the editor.
            handle: '.design-local-style-grip',
            threshold: 3,
            onStart: () => setDragging(true),
            onEnd: () => setDragging(false),
            canDrop: (target, drag) => moveTo(drag.from, target) != null,
            onDrop: (target, drag) => {
              const params = moveTo(drag.from, target)
              if (params && !devRefuses(designKit, 'style.move')) void run('style.move', params)
            },
            preview: (drag) => <span className="design-drag-label design-r11">{leafOf(shown.find((s) => s.id === drag.from)?.name ?? '')}</span>,
          }}
          testId={`design-local-styles-${slot}-list`}
        />
      </div>
      {menu ? (
        <ContextMenu
          anchor={{ left: menu.x, top: menu.y, right: menu.x, bottom: menu.y }}
          offset={0}
          portal
          returnFocus={menuReturn}
          onClose={() => setMenu(null)}
        >
          {menuRows([
            { label: t('Edit style'), onSelect: () => openStylePicker({ ids: [], slot, edit: menu.style.id, y: menu.y }) },
            { label: t('Duplicate'), onSelect: () => !devRefuses(designKit, 'style.duplicate') && void run('style.duplicate', { style: menu.style.id }) },
            { label: t('Delete'), onSelect: () => !devRefuses(designKit, 'style.delete') && void run('style.delete', { style: menu.style.id }) },
          ])}
        </ContextMenu>
      ) : null}
      {folderMenu ? (
        <ContextMenu
          anchor={{ left: folderMenu.x, top: folderMenu.y, right: folderMenu.x, bottom: folderMenu.y }}
          offset={0}
          portal
          returnFocus={menuReturn}
          onClose={() => setFolderMenu(null)}
        >
          {menuRows([{ label: t('Rename folder'), onSelect: () => !devRefuses(designKit, 'style.renameFolder') && setRenaming(folderMenu.folder), testId: 'design-local-folder-menu-rename' }])}
        </ContextMenu>
      ) : null}
    </div>
  )
}

